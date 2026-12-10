//! Ollama adapter (https://github.com/ollama/ollama/blob/main/docs/api.md).

use super::*;
use futures_util::StreamExt;
use serde_json::json;
use std::time::Duration;

pub struct Ollama {
    base: String,
    http: reqwest::Client,
}

impl Ollama {
    pub fn new(base: &str) -> Self {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .no_proxy()
            .build()
            .expect("http client");
        Self {
            base: base.trim_end_matches('/').to_string(),
            http,
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    async fn check(resp: reqwest::Response, model: &str) -> Result<reqwest::Response> {
        if resp.status().is_success() {
            return Ok(resp);
        }
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if status == reqwest::StatusCode::NOT_FOUND && body.contains("not found") {
            return Err(ProviderError::ModelMissing(model.into()));
        }
        Err(ProviderError::Engine(format!("{status}: {body}")))
    }

    pub async fn version(&self) -> Result<String> {
        let v: Value = self
            .http
            .get(self.url("/api/version"))
            .send()
            .await?
            .json()
            .await?;
        Ok(format!("ollama {}", v["version"].as_str().unwrap_or("?")))
    }

    pub async fn list_models(&self) -> Result<Vec<InstalledModel>> {
        let v: Value = self
            .http
            .get(self.url("/api/tags"))
            .send()
            .await?
            .json()
            .await?;
        Ok(v["models"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|m| InstalledModel {
                        name: m["name"].as_str().unwrap_or_default().to_string(),
                        size_bytes: m["size"].as_u64().unwrap_or(0),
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
                .map(|c| json!({ "function": { "name": c.name, "arguments": c.arguments } }))
                .collect();
        }
        if let Some(n) = &m.tool_name {
            v["tool_name"] = json!(n);
        }
        v
    }

    pub fn request_body(req: &ChatRequest) -> Value {
        let mut body = json!({
            "model": req.model,
            "messages": req.messages.iter().map(Self::message_json).collect::<Vec<_>>(),
            "stream": true,
            "options": { "num_ctx": req.num_ctx },
        });
        if let Some(t) = req.temperature {
            body["options"]["temperature"] = json!(t);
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

    /// Applies one streamed NDJSON line to the outcome. Returns `true` when done.
    pub fn apply_line(line: &str, out: &mut ChatOutcome) -> Result<(Option<String>, bool)> {
        let v: Value = serde_json::from_str(line)
            .map_err(|e| ProviderError::Engine(format!("bad stream line: {e}")))?;
        if let Some(err) = v["error"].as_str() {
            return Err(ProviderError::Engine(err.to_string()));
        }
        let mut token = None;
        if let Some(c) = v["message"]["content"].as_str() {
            if !c.is_empty() {
                out.content.push_str(c);
                token = Some(c.to_string());
            }
        }
        if let Some(calls) = v["message"]["tool_calls"].as_array() {
            for c in calls {
                let args = match &c["function"]["arguments"] {
                    Value::String(s) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
                    other => other.clone(),
                };
                out.tool_calls.push(ToolCall {
                    name: c["function"]["name"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    arguments: args,
                    id: String::new(),
                });
            }
        }
        Ok((token, v["done"].as_bool().unwrap_or(false)))
    }

    pub async fn chat(
        &self,
        req: &ChatRequest,
        tokens: &mpsc::Sender<String>,
    ) -> Result<ChatOutcome> {
        let resp = self
            .http
            .post(self.url("/api/chat"))
            .json(&Self::request_body(req))
            .send()
            .await?;
        let resp = Self::check(resp, &req.model).await?;
        let mut stream = resp.bytes_stream();
        let mut lines = LineBuffer::default();
        let mut out = ChatOutcome::default();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            for line in lines.push(&chunk) {
                let (tok, done) = Self::apply_line(&line, &mut out)?;
                if let Some(t) = tok {
                    let _ = tokens.send(t).await;
                }
                if done {
                    return Ok(out);
                }
            }
        }
        if let Some(line) = lines.finish() {
            let (tok, _) = Self::apply_line(&line, &mut out)?;
            if let Some(t) = tok {
                let _ = tokens.send(t).await;
            }
        }
        Ok(out)
    }

    pub async fn embed(&self, model: &str, input: &[String]) -> Result<Vec<Vec<f32>>> {
        let resp = self
            .http
            .post(self.url("/api/embed"))
            .json(&json!({ "model": model, "input": input }))
            .send()
            .await?;
        let v: Value = Self::check(resp, model).await?.json().await?;
        let embs = v["embeddings"]
            .as_array()
            .ok_or_else(|| ProviderError::Engine("no embeddings in response".into()))?
            .iter()
            .map(|e| {
                e.as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_f64())
                            .map(|x| x as f32)
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect();
        Ok(embs)
    }

    pub async fn pull(&self, model: &str, progress: &mpsc::Sender<PullProgress>) -> Result<()> {
        let resp = self
            .http
            .post(self.url("/api/pull"))
            .json(&json!({ "model": model, "stream": true }))
            .send()
            .await?;
        let resp = Self::check(resp, model).await?;
        let mut stream = resp.bytes_stream();
        let mut lines = LineBuffer::default();
        while let Some(chunk) = stream.next().await {
            for line in lines.push(&chunk?) {
                let v: Value = serde_json::from_str(&line)
                    .map_err(|e| ProviderError::Engine(e.to_string()))?;
                if let Some(err) = v["error"].as_str() {
                    return Err(ProviderError::Engine(err.to_string()));
                }
                let p = PullProgress {
                    status: v["status"].as_str().unwrap_or_default().to_string(),
                    completed: v["completed"].as_u64().unwrap_or(0),
                    total: v["total"].as_u64().unwrap_or(0),
                };
                let ok = p.status == "success";
                let _ = progress.send(p).await;
                if ok {
                    return Ok(());
                }
            }
        }
        Err(ProviderError::Engine(
            "download ended before completion".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_stream_lines() {
        let mut out = ChatOutcome::default();
        let (t, d) = Ollama::apply_line(
            r#"{"message":{"role":"assistant","content":"Olá"},"done":false}"#,
            &mut out,
        )
        .unwrap();
        assert_eq!((t.as_deref(), d), (Some("Olá"), false));
        let (_, d) = Ollama::apply_line(
            r#"{"message":{"role":"assistant","content":"","tool_calls":[{"function":{"name":"read_file","arguments":{"path":"/x"}}}]},"done":true}"#,
            &mut out,
        )
        .unwrap();
        assert!(d);
        assert_eq!(out.content, "Olá");
        assert_eq!(out.tool_calls[0].name, "read_file");
        assert_eq!(out.tool_calls[0].arguments["path"], "/x");
        assert!(Ollama::apply_line(r#"{"error":"boom"}"#, &mut out).is_err());
    }

    #[test]
    fn request_includes_tools() {
        let req = ChatRequest {
            model: "m".into(),
            messages: vec![Message::new("user", "hi")],
            tools: vec![ToolSpec {
                name: "t".into(),
                description: "d".into(),
                parameters: json!({"type":"object"}),
            }],
            num_ctx: 4096,
            temperature: Some(0.2),
        };
        let b = Ollama::request_body(&req);
        assert_eq!(b["tools"][0]["function"]["name"], "t");
        assert_eq!(b["options"]["num_ctx"], 4096);
        assert_eq!(b["messages"][0]["content"], "hi");
    }
}
