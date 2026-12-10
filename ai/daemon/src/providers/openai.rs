//! OpenAI-compatible adapter. Used for:
//! * llama.cpp's `llama-server` (local, offline), and
//! * online providers exposing the `/v1/chat/completions` API.

use super::*;
use futures_util::StreamExt;
use serde_json::json;
use std::collections::BTreeMap;
use std::time::Duration;

pub struct OpenAiCompat {
    base: String,
    api_key: Option<String>,
    label: &'static str,
    http: reqwest::Client,
}

impl OpenAiCompat {
    /// `base` ends in `/v1` for online APIs; for llama-server pass its root URL.
    pub fn new(base: &str, api_key: Option<String>, label: &'static str, local: bool) -> Self {
        let mut b = reqwest::Client::builder().connect_timeout(Duration::from_secs(5));
        if local {
            b = b.no_proxy();
        }
        let mut base = base.trim_end_matches('/').to_string();
        if !base.ends_with("/v1") {
            base.push_str("/v1");
        }
        Self {
            base,
            api_key,
            label,
            http: b.build().expect("http client"),
        }
    }

    pub fn label(&self) -> &'static str {
        self.label
    }

    fn req(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let r = self.http.request(method, format!("{}{}", self.base, path));
        match &self.api_key {
            Some(k) => r.bearer_auth(k),
            None => r,
        }
    }

    async fn check(resp: reqwest::Response) -> Result<reqwest::Response> {
        if resp.status().is_success() {
            Ok(resp)
        } else {
            let s = resp.status();
            Err(ProviderError::Engine(format!(
                "{s}: {}",
                resp.text().await.unwrap_or_default()
            )))
        }
    }

    pub async fn health(&self) -> Result<String> {
        Self::check(self.req(reqwest::Method::GET, "/models").send().await?).await?;
        Ok(self.label.to_string())
    }

    pub async fn list_models(&self) -> Result<Vec<InstalledModel>> {
        let v: Value = Self::check(self.req(reqwest::Method::GET, "/models").send().await?)
            .await?
            .json()
            .await?;
        Ok(v["data"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m["id"].as_str())
                    .map(|n| InstalledModel {
                        name: n.into(),
                        size_bytes: 0,
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    fn message_json(m: &Message) -> Value {
        let mut v = json!({ "role": m.role, "content": m.content });
        if !m.tool_calls.is_empty() {
            v["tool_calls"] = m
                .tool_calls
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let id = if c.id.is_empty() { format!("call_{i}") } else { c.id.clone() };
                    json!({ "id": id, "type": "function", "function": { "name": c.name, "arguments": c.arguments.to_string() } })
                })
                .collect();
        }
        if let Some(id) = &m.tool_call_id {
            v["tool_call_id"] = json!(id);
        }
        v
    }

    pub fn request_body(req: &ChatRequest) -> Value {
        let mut body = json!({
            "model": req.model,
            "messages": req.messages.iter().map(Self::message_json).collect::<Vec<_>>(),
            "stream": true,
        });
        if let Some(t) = req.temperature {
            body["temperature"] = json!(t);
        }
        if !req.tools.is_empty() {
            body["tools"] = req
                .tools
                .iter()
                .map(|t| json!({ "type": "function", "function": { "name": t.name, "description": t.description, "parameters": t.parameters } }))
                .collect();
        }
        body
    }

    /// Applies one SSE `data:` payload. Tool-call fragments are accumulated by index.
    pub fn apply_event(
        data: &str,
        out: &mut ChatOutcome,
        partial: &mut BTreeMap<u64, (String, String, String)>,
    ) -> Result<Option<String>> {
        let v: Value = serde_json::from_str(data)
            .map_err(|e| ProviderError::Engine(format!("bad SSE event: {e}")))?;
        if let Some(err) = v.get("error") {
            return Err(ProviderError::Engine(err.to_string()));
        }
        let delta = &v["choices"][0]["delta"];
        let mut token = None;
        if let Some(c) = delta["content"].as_str() {
            if !c.is_empty() {
                out.content.push_str(c);
                token = Some(c.to_string());
            }
        }
        if let Some(calls) = delta["tool_calls"].as_array() {
            for c in calls {
                let idx = c["index"].as_u64().unwrap_or(0);
                let e = partial.entry(idx).or_default();
                if let Some(id) = c["id"].as_str() {
                    e.0 = id.to_string();
                }
                if let Some(n) = c["function"]["name"].as_str() {
                    e.1.push_str(n);
                }
                if let Some(a) = c["function"]["arguments"].as_str() {
                    e.2.push_str(a);
                }
            }
        }
        Ok(token)
    }

    pub fn finish_calls(partial: BTreeMap<u64, (String, String, String)>, out: &mut ChatOutcome) {
        for (_, (id, name, args)) in partial {
            let arguments = serde_json::from_str(&args).unwrap_or(Value::String(args));
            out.tool_calls.push(ToolCall {
                name,
                arguments,
                id,
            });
        }
    }

    pub async fn chat(
        &self,
        req: &ChatRequest,
        tokens: &mpsc::Sender<String>,
    ) -> Result<ChatOutcome> {
        let resp = self
            .req(reqwest::Method::POST, "/chat/completions")
            .json(&Self::request_body(req))
            .send()
            .await?;
        let mut stream = Self::check(resp).await?.bytes_stream();
        let mut lines = LineBuffer::default();
        let mut out = ChatOutcome::default();
        let mut partial = BTreeMap::new();
        'outer: while let Some(chunk) = stream.next().await {
            for line in lines.push(&chunk?) {
                let Some(data) = line.strip_prefix("data:").map(str::trim) else {
                    continue;
                };
                if data == "[DONE]" {
                    break 'outer;
                }
                if let Some(t) = Self::apply_event(data, &mut out, &mut partial)? {
                    let _ = tokens.send(t).await;
                }
            }
        }
        Self::finish_calls(partial, &mut out);
        Ok(out)
    }

    pub async fn embed(&self, model: &str, input: &[String]) -> Result<Vec<Vec<f32>>> {
        let resp = self
            .req(reqwest::Method::POST, "/embeddings")
            .json(&json!({ "model": model, "input": input }))
            .send()
            .await?;
        let v: Value = Self::check(resp).await?.json().await?;
        Ok(v["data"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|d| {
                        d["embedding"]
                            .as_array()
                            .map(|e| {
                                e.iter()
                                    .filter_map(|x| x.as_f64())
                                    .map(|x| x as f32)
                                    .collect()
                            })
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_url_normalization() {
        assert_eq!(
            OpenAiCompat::new("http://127.0.0.1:8080/", None, "llama.cpp", true).base,
            "http://127.0.0.1:8080/v1"
        );
        assert_eq!(
            OpenAiCompat::new("https://api.x.com/v1", None, "online", false).base,
            "https://api.x.com/v1"
        );
    }

    #[test]
    fn accumulates_streamed_tool_calls() {
        let mut out = ChatOutcome::default();
        let mut partial = BTreeMap::new();
        let evs = [
            r#"{"choices":[{"delta":{"content":"Vou ler"}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"read_","arguments":"{\"pa"}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"file","arguments":"th\":\"/a\"}"}}]}}]}"#,
        ];
        let toks: Vec<_> = evs
            .iter()
            .filter_map(|e| OpenAiCompat::apply_event(e, &mut out, &mut partial).unwrap())
            .collect();
        OpenAiCompat::finish_calls(partial, &mut out);
        assert_eq!(toks, vec!["Vou ler"]);
        assert_eq!(out.tool_calls.len(), 1);
        assert_eq!(out.tool_calls[0].name, "read_file");
        assert_eq!(out.tool_calls[0].id, "c1");
        assert_eq!(out.tool_calls[0].arguments["path"], "/a");
    }

    #[test]
    fn tool_messages_roundtrip() {
        let mut m = Message::new("assistant", "");
        m.tool_calls.push(ToolCall {
            name: "t".into(),
            arguments: json!({"a":1}),
            id: String::new(),
        });
        let v = OpenAiCompat::message_json(&m);
        assert_eq!(v["tool_calls"][0]["id"], "call_0");
        assert_eq!(v["tool_calls"][0]["function"]["arguments"], "{\"a\":1}");
    }
}
