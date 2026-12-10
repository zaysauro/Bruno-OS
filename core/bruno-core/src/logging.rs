//! Structured logging. Level is controlled by `BRUNO_LOG` (e.g. `info`,
//! `bruno_ai=debug`). JSON output is used when stdout is not a terminal
//! (journald/systemd) or when `BRUNO_LOG_JSON=1`.

use std::io::IsTerminal;
use tracing_subscriber::EnvFilter;

pub fn init() {
    let filter = EnvFilter::try_from_env("BRUNO_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    let json = std::env::var("BRUNO_LOG_JSON")
        .map(|v| v == "1")
        .unwrap_or(false)
        || !std::io::stderr().is_terminal();
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr);
    let _ = if json {
        builder.json().flatten_event(true).try_init()
    } else {
        builder.compact().try_init()
    };
}
