//! BRUNO CORE — shared infrastructure for every BRUNO OS service.
//!
//! * [`paths`]: XDG-compliant locations for config, data and runtime files.
//! * [`config`]: layered TOML configuration (system → user).
//! * [`permissions`]: per-tool policy and filesystem sandbox.
//! * [`audit`]: append-only audit log of privileged operations.
//! * [`logging`]: structured logging setup.

pub mod audit;
pub mod config;
pub mod logging;
pub mod paths;
pub mod permissions;

/// Version of the BRUNO OS platform these crates belong to.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the effective UID of the current process (Linux only, via /proc).
pub fn current_uid() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find(|l| l.starts_with("Uid:"))
        .and_then(|l| l.split_whitespace().nth(2))
        .and_then(|v| v.parse().ok())
}
