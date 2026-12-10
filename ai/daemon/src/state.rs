//! Shared daemon state.

use crate::config::{AiConfig, BackendKind};
use crate::hardware::{self, Hardware};
use crate::memory::Memory;
use crate::online::Connectivity;
use crate::profiles::Catalog;
use crate::providers::{ollama::Ollama, openai::OpenAiCompat, Backend};
use bruno_core::audit::AuditLog;
use bruno_core::permissions::Policy;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};
use std::time::Instant;

pub struct PendingAction {
    pub id: String,
    pub tool: String,
    pub args: Value,
    pub created: Instant,
}

pub struct State {
    pub cfg: AiConfig,
    pub policy: Policy,
    pub memory: Memory,
    pub audit: AuditLog,
    pub catalog: Catalog,
    pub hardware: RwLock<Hardware>,
    pub local: Backend,
    pub online_backend: Option<Backend>,
    pub connectivity: Connectivity,
    pub pending: Mutex<HashMap<String, PendingAction>>,
    pub web: reqwest::Client,
    pub token: String,
    pub data_dir: PathBuf,
}

impl State {
    pub fn new(cfg: AiConfig, data_dir: PathBuf, token: String) -> anyhow::Result<Self> {
        let memory = Memory::open(&data_dir.join("memory.db"))?;
        let audit = AuditLog::open(&data_dir.join("audit.db"))?;
        Ok(Self::with_parts(cfg, data_dir, token, memory, audit))
    }

    pub fn with_parts(
        cfg: AiConfig,
        data_dir: PathBuf,
        token: String,
        memory: Memory,
        audit: AuditLog,
    ) -> Self {
        let local = match cfg.ai.backend {
            BackendKind::Ollama => Backend::Ollama(Ollama::new(&cfg.ai.ollama_url)),
            BackendKind::Llamacpp => Backend::OpenAi(OpenAiCompat::new(
                &cfg.ai.llamacpp_url,
                None,
                "llama.cpp",
                true,
            )),
        };
        let online_backend = (cfg.online.enabled && !cfg.online.model.is_empty()).then(|| {
            Backend::OpenAi(OpenAiCompat::new(
                &cfg.online.provider_url,
                cfg.online_api_key(),
                "online",
                false,
            ))
        });
        let web = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::custom(|a| {
                if a.previous().len() >= 5 || !crate::tools::url_host_is_public_literal(a.url()) {
                    a.stop()
                } else {
                    a.follow()
                }
            }))
            .user_agent(concat!("BrunoOS-AI/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("http client");
        Self {
            policy: Policy::from_config(&cfg.permissions),
            connectivity: Connectivity::new(&cfg.online.probe_url),
            hardware: RwLock::new(hardware::detect(&data_dir)),
            catalog: Catalog::builtin(),
            pending: Mutex::new(HashMap::new()),
            memory,
            audit,
            local,
            online_backend,
            web,
            token,
            data_dir,
            cfg,
        }
    }

    pub fn profile(&self) -> crate::profiles::Profile {
        self.catalog
            .resolve(&self.cfg.ai.profile, &self.hardware.read().unwrap())
            .clone()
    }
}
