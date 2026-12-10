//! `bruno-aid` — BRUNO AI daemon. Runs as a systemd *user* service.

use anyhow::{bail, Context, Result};
use bruno_ai::{api, config::AiConfig, state::State};
use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::sync::Arc;

#[derive(Parser)]
#[command(name = "bruno-aid", version, about = "BRUNO AI daemon")]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the daemon (default).
    Serve,
    /// Print detected hardware and the recommended AI profile as JSON.
    Hardware,
    /// Print the effective configuration.
    Config,
}

fn write_private(path: &std::path::Path, content: &str) -> Result<()> {
    use std::io::Write;
    let _ = std::fs::remove_file(path);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(content.as_bytes())?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    bruno_core::logging::init();
    let cli = Cli::parse();
    let cfg = AiConfig::load()?;
    let data_dir = std::env::var_os("BRUNO_AI_DATA_DIR")
        .map(Into::into)
        .unwrap_or_else(bruno_core::paths::data_dir);

    match cli.cmd.unwrap_or(Cmd::Serve) {
        Cmd::Hardware => {
            let hw = bruno_ai::hardware::detect(&data_dir);
            let rec = bruno_ai::profiles::Catalog::builtin().recommend(&hw);
            println!(
                "{}",
                serde_json::to_string_pretty(
                    &serde_json::json!({ "hardware": hw, "recommendation": rec })
                )?
            );
            return Ok(());
        }
        Cmd::Config => {
            println!("{}", toml::to_string_pretty(&cfg)?);
            return Ok(());
        }
        Cmd::Serve => {}
    }

    if bruno_core::current_uid() == Some(0) {
        bail!("bruno-aid must not run as root; it is a per-user service (systemctl --user start bruno-ai)");
    }
    let addr: SocketAddr = cfg
        .server
        .listen
        .parse()
        .context("invalid [server] listen address")?;
    if !addr.ip().is_loopback() {
        bail!("refusing to listen on non-loopback address {addr}");
    }

    std::fs::create_dir_all(&data_dir)?;
    std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700))?;
    let runtime = bruno_core::paths::runtime_dir();
    std::fs::create_dir_all(&runtime)?;
    std::fs::set_permissions(&runtime, std::fs::Permissions::from_mode(0o700))?;

    let token = bruno_ai::random_token()?;
    let state = Arc::new(State::new(cfg, data_dir.clone(), token.clone())?);

    // Fall back to an ephemeral port if the configured one is taken (multi-user systems).
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            tracing::warn!(%addr, error = %e, "port busy, using an ephemeral port");
            tokio::net::TcpListener::bind((addr.ip(), 0)).await?
        }
    };
    let local = listener.local_addr()?;
    write_private(&runtime.join("ai-token"), &token)?;
    write_private(&runtime.join("ai-endpoint"), &format!("http://{local}"))?;
    let reaper = state.clone();
    tokio::spawn(async move {
        let mut t = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            t.tick().await;
            if let bruno_ai::providers::Backend::Managed(b) = &reaper.local {
                b.reap_idle().await;
            }
        }
    });
    tracing::info!(endpoint = %local, data = %data_dir.display(), engine = state.local.name(), "BRUNO AI ready");

    axum::serve(listener, api::router(state))
        .with_graceful_shutdown(async {
            let mut term =
                tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                    .expect("signal");
            tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
            tracing::info!("shutting down");
        })
        .await?;
    let _ = std::fs::remove_file(runtime.join("ai-token"));
    let _ = std::fs::remove_file(runtime.join("ai-endpoint"));
    Ok(())
}
