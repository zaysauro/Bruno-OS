//! BRUNO AI — the native AI service of BRUNO OS.
//!
//! Architecture (see `ARCHITECTURE.md`):
//! `api` (HTTP) → `agent` (context + tool loop) → `router` (engine/model) →
//! `providers` (Ollama, llama.cpp, online) ; `memory` (SQLite) ; `tools`
//! (permissioned actions) ; `hardware`/`profiles` (model recommendation).

pub mod agent;
pub mod api;
pub mod config;
pub mod documents;
pub mod hardware;
pub mod memory;
pub mod online;
pub mod profiles;
pub mod providers;
pub mod router;
pub mod state;
pub mod tools;
pub mod writer;

/// Generates a random hex token from the kernel CSPRNG.
pub fn random_token() -> std::io::Result<String> {
    use std::io::Read;
    let mut b = [0u8; 32];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}
