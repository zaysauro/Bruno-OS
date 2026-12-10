//! Task router: picks the engine (local or online) and the model for a request.

use crate::providers::{Backend, InstalledModel, ProviderError};
use crate::state::State;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Local engine only (works offline).
    Local,
    /// Online provider only.
    Online,
    /// Local first; online if the local engine is unavailable.
    #[default]
    Auto,
}

pub struct Selection<'a> {
    pub backend: &'a Backend,
    pub model: String,
    pub engine: String,
}

/// Does an installed model satisfy the requested name? (`llama3` ≙ `llama3:latest`)
pub fn matches(installed: &str, wanted: &str) -> bool {
    installed == wanted || (!wanted.contains(':') && installed == format!("{wanted}:latest"))
}

pub fn is_embedding_model(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("embed") || n.contains("minilm") || n.contains("bge")
}

/// Chooses a chat model among the installed ones.
pub fn choose_model(installed: &[InstalledModel], preferred: &[&str]) -> Option<String> {
    for want in preferred.iter().filter(|w| !w.is_empty()) {
        if let Some(m) = installed.iter().find(|m| matches(&m.name, want)) {
            return Some(m.name.clone());
        }
    }
    installed
        .iter()
        .find(|m| !is_embedding_model(&m.name))
        .map(|m| m.name.clone())
}

pub async fn select<'a>(
    state: &'a State,
    mode: Mode,
    requested: Option<&str>,
) -> Result<Selection<'a>, String> {
    let online = || async {
        let Some(b) = &state.online_backend else {
            return Err(
                "O provedor online não está configurado (veja [online] em ai.toml).".to_string(),
            );
        };
        if !state.connectivity.is_online().await {
            return Err(
                "Sem conexão com a internet: o modo online não está disponível. Use o modo local."
                    .to_string(),
            );
        }
        Ok(Selection {
            backend: b,
            model: requested
                .filter(|r| !r.is_empty())
                .unwrap_or(&state.cfg.online.model)
                .to_string(),
            engine: "online".into(),
        })
    };
    if mode == Mode::Online {
        return online().await;
    }
    let profile = state.profile();
    match state.local.list_models().await {
        Ok(installed) => {
            let prefs = [
                requested.unwrap_or(""),
                state.cfg.ai.chat_model.as_str(),
                profile.chat.as_str(),
            ];
            match choose_model(&installed, &prefs) {
                Some(model) => Ok(Selection { backend: &state.local, model, engine: state.local.name().into() }),
                None if mode == Mode::Auto && state.online_backend.is_some() => online().await,
                None => Err(format!(
                    "Nenhum modelo de IA instalado. Baixe o modelo recomendado ({}) com: bruno models pull {}",
                    profile.name, profile.chat
                )),
            }
        }
        Err(e @ ProviderError::Unreachable(_)) => {
            if mode == Mode::Auto && state.online_backend.is_some() {
                online().await
            } else {
                Err(format!("{e} (systemctl status ollama)"))
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(n: &str) -> InstalledModel {
        InstalledModel {
            name: n.into(),
            size_bytes: 1,
        }
    }

    #[test]
    fn model_choice() {
        let inst = vec![
            m("nomic-embed-text:latest"),
            m("llama3.2:3b"),
            m("qwen2.5:7b"),
        ];
        assert_eq!(
            choose_model(&inst, &["", "", "qwen2.5:7b"]).unwrap(),
            "qwen2.5:7b"
        );
        assert_eq!(
            choose_model(&inst, &["llama3.2:3b", "", "qwen2.5:7b"]).unwrap(),
            "llama3.2:3b"
        );
        // Profile model missing → first installed chat model (skips embedding models).
        assert_eq!(
            choose_model(&inst, &["", "", "qwen2.5:14b"]).unwrap(),
            "llama3.2:3b"
        );
        assert!(choose_model(&[m("all-minilm:latest")], &["x"]).is_none());
        assert!(matches("phi3:latest", "phi3"));
        assert!(!matches("phi3:mini", "phi3"));
    }
}
