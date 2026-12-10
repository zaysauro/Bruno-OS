//! BRUNO AI configuration (`/etc/bruno-os/ai.toml`, `~/.config/bruno-os/ai.toml`).

use bruno_core::permissions::PolicyConfig;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiConfig {
    pub server: ServerConfig,
    pub ai: EngineConfig,
    pub online: OnlineConfig,
    pub permissions: PolicyConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    /// Loopback address to listen on. Non-loopback addresses are refused.
    pub listen: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:7878".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BackendKind {
    Ollama,
    #[default]
    Llamacpp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlamaMode {
    /// BRUNO AI starts and stops llama-server itself (default).
    #[default]
    Managed,
    /// Use an already running llama-server at `llamacpp_url`.
    External,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    pub backend: BackendKind,
    /// `auto`, `lite`, `standard` or `advanced`.
    pub profile: String,
    pub ollama_url: String,
    pub llamacpp_url: String,
    pub llamacpp_mode: LlamaMode,
    /// llama-server binary used in managed mode.
    pub llama_server: String,
    /// Layers offloaded to the GPU (Vulkan). -1 = automatic.
    pub gpu_layers: i32,
    /// Managed engines are stopped after this many idle minutes.
    pub idle_minutes: u64,
    /// Overrides the profile's chat model when non-empty.
    pub chat_model: String,
    /// Overrides the profile's embedding model when non-empty.
    pub embed_model: String,
    /// Maximum tool-call rounds per chat turn.
    pub max_tool_rounds: usize,
    /// Context window requested from the backend.
    pub num_ctx: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            backend: BackendKind::Llamacpp,
            profile: "auto".into(),
            ollama_url: "http://127.0.0.1:11434".into(),
            llamacpp_url: "http://127.0.0.1:8080".into(),
            llamacpp_mode: LlamaMode::Managed,
            llama_server: "/usr/lib64/bruno-os/llama/llama-server".into(),
            gpu_layers: -1,
            idle_minutes: 10,
            chat_model: String::new(),
            embed_model: String::new(),
            max_tool_rounds: 4,
            num_ctx: 8192,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineConfig {
    /// Allows using an online (OpenAI-compatible) provider.
    pub enabled: bool,
    pub provider_url: String,
    pub model: String,
    /// File holding the API key (never put keys in this config file).
    pub api_key_file: String,
    /// SearxNG-compatible search endpoint (`.../search`). Empty = disabled.
    pub search_url: String,
    /// URL fetched to decide whether the machine is online.
    pub probe_url: String,
    /// Allows tools to fetch web pages.
    pub allow_web_tools: bool,
}

impl Default for OnlineConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider_url: "https://api.openai.com/v1".into(),
            model: String::new(),
            api_key_file: "~/.config/bruno-os/secrets/online-api-key".into(),
            search_url: String::new(),
            probe_url: "https://fedoraproject.org/static/hotspot.txt".into(),
            allow_web_tools: true,
        }
    }
}

impl AiConfig {
    pub fn load() -> anyhow::Result<Self> {
        bruno_core::config::load("ai")
    }

    /// Reads the online API key, if configured. The key is never logged.
    pub fn online_api_key(&self) -> Option<String> {
        let p = bruno_core::paths::expand_tilde(&self.online.api_key_file);
        std::fs::read_to_string(p)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_partial_config() {
        let c: AiConfig =
            toml::from_str("[ai]\nbackend='llamacpp'\nprofile='lite'\n[online]\nenabled=true\n")
                .unwrap();
        assert_eq!(c.ai.backend, BackendKind::Llamacpp);
        assert_eq!(c.ai.profile, "lite");
        assert!(c.online.enabled);
        assert_eq!(c.server.listen, "127.0.0.1:7878");
        assert_eq!(c.ai.max_tool_rounds, 4);
    }

    #[test]
    fn shipped_default_config_parses() {
        let s = include_str!("../data/ai.toml");
        let c: AiConfig = toml::from_str(s).unwrap();
        assert_eq!(c.ai.profile, "auto");
    }
}
