//! Inference adapters. The rest of BRUNO AI talks only to [`Backend`], so
//! the inference engine (Ollama, llama.cpp, an online API) is swappable.

pub mod llamacpp;
pub mod ollama;
pub mod openai;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
    /// Provider-assigned id (OpenAI-style APIs); empty for Ollama.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub role: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    /// For role=tool: which call this answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
}

impl Message {
    pub fn new(role: &str, content: impl Into<String>) -> Self {
        Self {
            role: role.into(),
            content: content.into(),
            tool_calls: vec![],
            tool_call_id: None,
            tool_name: None,
        }
    }
}

/// JSON-schema description of a tool offered to the model.
#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
    pub num_ctx: u32,
    pub temperature: Option<f32>,
}

/// Final result of one model call.
#[derive(Debug, Clone, Default)]
pub struct ChatOutcome {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct InstalledModel {
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PullProgress {
    pub status: String,
    pub completed: u64,
    pub total: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("inference engine at {0} is not reachable — is the service running?")]
    Unreachable(String),
    #[error("model '{0}' is not installed")]
    ModelMissing(String),
    #[error("engine error: {0}")]
    Engine(String),
    #[error("not supported by this engine: {0}")]
    Unsupported(&'static str),
}

impl From<reqwest::Error> for ProviderError {
    fn from(e: reqwest::Error) -> Self {
        if e.is_connect() || e.is_timeout() {
            ProviderError::Unreachable(
                e.url()
                    .map(|u| u.origin().ascii_serialization())
                    .unwrap_or_default(),
            )
        } else {
            ProviderError::Engine(e.to_string())
        }
    }
}

pub type Result<T> = std::result::Result<T, ProviderError>;

pub enum Backend {
    Ollama(ollama::Ollama),
    OpenAi(openai::OpenAiCompat),
    Managed(Box<llamacpp::LlamaManaged>),
}

impl Backend {
    pub fn name(&self) -> &str {
        match self {
            Backend::Ollama(_) => "ollama",
            Backend::OpenAi(o) => o.label(),
            Backend::Managed(_) => "llama.cpp",
        }
    }

    pub async fn health(&self) -> Result<String> {
        match self {
            Backend::Ollama(b) => b.version().await,
            Backend::OpenAi(b) => b.health().await,
            Backend::Managed(b) => b.health().await,
        }
    }

    pub async fn list_models(&self) -> Result<Vec<InstalledModel>> {
        match self {
            Backend::Ollama(b) => b.list_models().await,
            Backend::OpenAi(b) => b.list_models().await,
            Backend::Managed(b) => b.list_models().await,
        }
    }

    /// Runs a chat completion, streaming content tokens into `tokens`.
    pub async fn chat(
        &self,
        req: &ChatRequest,
        tokens: &mpsc::Sender<String>,
    ) -> Result<ChatOutcome> {
        match self {
            Backend::Ollama(b) => b.chat(req, tokens).await,
            Backend::OpenAi(b) => b.chat(req, tokens).await,
            Backend::Managed(b) => b.chat(req, tokens).await,
        }
    }

    pub async fn embed(&self, model: &str, input: &[String]) -> Result<Vec<Vec<f32>>> {
        match self {
            Backend::Ollama(b) => b.embed(model, input).await,
            Backend::OpenAi(b) => b.embed(model, input).await,
            Backend::Managed(b) => b.embed(model, input).await,
        }
    }

    pub async fn pull(&self, model: &str, progress: &mpsc::Sender<PullProgress>) -> Result<()> {
        match self {
            Backend::Ollama(b) => b.pull(model, progress).await,
            Backend::Managed(b) => b.pull(model, progress).await,
            Backend::OpenAi(_) => Err(ProviderError::Unsupported(
                "downloading models through this engine; use `bruno models download` for GGUF files",
            )),
        }
    }
}

/// Splits a byte stream into lines (NDJSON / SSE framing).
#[derive(Default)]
pub(crate) struct LineBuffer {
    buf: Vec<u8>,
}

impl LineBuffer {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.buf.extend_from_slice(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.buf.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=pos).collect();
            let s = String::from_utf8_lossy(&line).trim().to_string();
            if !s.is_empty() {
                out.push(s);
            }
        }
        out
    }

    pub fn finish(&mut self) -> Option<String> {
        let s = String::from_utf8_lossy(&std::mem::take(&mut self.buf))
            .trim()
            .to_string();
        (!s.is_empty()).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_buffer_handles_split_chunks() {
        let mut lb = LineBuffer::default();
        assert!(lb.push(b"{\"a\":").is_empty());
        assert_eq!(
            lb.push(b"1}\n{\"b\":2}\n\n{\"c\""),
            vec!["{\"a\":1}", "{\"b\":2}"]
        );
        assert_eq!(lb.finish().as_deref(), Some("{\"c\""));
    }
}
