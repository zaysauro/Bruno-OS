//! XDG base directories for BRUNO OS.

use std::env;
use std::path::{Path, PathBuf};

const APP: &str = "bruno-os";

/// The user's home directory (`$HOME`), falling back to `/`.
pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    match env::var_os(var) {
        Some(v) if !v.is_empty() && Path::new(&v).is_absolute() => PathBuf::from(v),
        _ => home().join(fallback),
    }
}

/// `$XDG_CONFIG_HOME/bruno-os`
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join(APP)
}

/// `$XDG_DATA_HOME/bruno-os`
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join(APP)
}

/// `$XDG_RUNTIME_DIR/bruno-os`, or a per-uid directory in /tmp.
pub fn runtime_dir() -> PathBuf {
    match env::var_os("XDG_RUNTIME_DIR") {
        Some(v) if !v.is_empty() => PathBuf::from(v).join(APP),
        _ => env::temp_dir().join(format!("{APP}-{}", crate::current_uid().unwrap_or(0))),
    }
}

/// System-wide configuration directory.
pub fn system_config_dir() -> PathBuf {
    PathBuf::from("/etc").join(APP)
}

/// Expands a leading `~` or `~/` to the home directory.
pub fn expand_tilde(p: &str) -> PathBuf {
    if p == "~" {
        home()
    } else if let Some(rest) = p.strip_prefix("~/") {
        home().join(rest)
    } else {
        PathBuf::from(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_expansion() {
        let h = home();
        assert_eq!(expand_tilde("~"), h);
        assert_eq!(expand_tilde("~/Docs"), h.join("Docs"));
        assert_eq!(expand_tilde("/etc"), PathBuf::from("/etc"));
        assert_eq!(expand_tilde("~user"), PathBuf::from("~user"));
    }
}
