//! Permission model for BRUNO OS tools.
//!
//! Every tool declares a [`Risk`]. The [`Policy`] maps tools to a
//! [`Decision`] (allow / ask / deny) and confines filesystem access to a set
//! of allowed roots, minus sensitive denied paths.
//!
//! Invariants enforced here (they cannot be relaxed by configuration):
//! * [`Risk::Destructive`] is never `Allow` — at best `Ask` (explicit user confirmation).
//! * [`Risk::Admin`] is always `Deny`: no tool may run as or escalate to root.
//! * Paths are canonicalized (symlinks and `..` resolved) before checks, so a
//!   symlink inside an allowed root cannot point outside it.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    /// Reads user data (files, documents).
    Read,
    /// Creates new files or modifies existing ones.
    Write,
    /// Talks to the internet.
    Network,
    /// Deletes or overwrites data.
    Destructive,
    /// Would require administrator privileges. Always denied.
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PermissionError {
    #[error("path {0} is outside the folders BRUNO AI may access")]
    OutsideRoots(PathBuf),
    #[error("path {0} is a protected location")]
    Protected(PathBuf),
    #[error("path {0} does not exist")]
    NotFound(PathBuf),
    #[error("path {0} must be absolute")]
    Relative(PathBuf),
    #[error("tool '{0}' is denied by policy")]
    Denied(String),
}

/// Raw, user-editable policy (the `[permissions]` table of ai.toml).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PolicyConfig {
    /// Folders the AI may read/write. `~` is expanded.
    pub allowed_roots: Vec<String>,
    /// Paths that are never accessible, even inside allowed roots.
    pub denied_paths: Vec<String>,
    /// Folder where generated documents are written by default.
    pub output_dir: String,
    /// Per-tool overrides, e.g. `web_fetch = "deny"`.
    pub tools: BTreeMap<String, Decision>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            allowed_roots: vec!["~".into()],
            denied_paths: [
                "~/.ssh",
                "~/.gnupg",
                "~/.pki",
                "~/.password-store",
                "~/.local/share/keyrings",
                "~/.mozilla",
                "~/.config/chromium",
                "~/.config/google-chrome",
                "~/.aws",
                "~/.kube",
                "~/.docker",
                "~/.netrc",
                "~/.config/bruno-os/secrets",
                "~/.local/share/bruno-os",
                "~/.bash_history",
                "~/.zsh_history",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            output_dir: "~/Documents/Bruno".into(),
            tools: BTreeMap::new(),
        }
    }
}

/// A resolved, enforceable policy.
#[derive(Debug, Clone)]
pub struct Policy {
    roots: Vec<PathBuf>,
    denied: Vec<PathBuf>,
    pub output_dir: PathBuf,
    tools: BTreeMap<String, Decision>,
}

/// Lexically normalizes an absolute path (resolves `.` and `..` without
/// touching the filesystem).
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Canonicalizes as much of `p` as exists, then appends the remaining
/// (not-yet-existing) components. Makes symlink escapes visible even for
/// files that are about to be created.
fn resolve(p: &Path) -> PathBuf {
    let p = normalize(p);
    let mut existing = p.clone();
    let mut tail = Vec::new();
    loop {
        if let Ok(c) = existing.canonicalize() {
            let mut r = c;
            for t in tail.iter().rev() {
                r.push(t);
            }
            return r;
        }
        match (
            existing.file_name().map(|f| f.to_owned()),
            existing.parent(),
        ) {
            (Some(name), Some(parent)) => {
                tail.push(name);
                existing = parent.to_path_buf();
            }
            _ => return p,
        }
    }
}

impl Policy {
    pub fn from_config(cfg: &PolicyConfig) -> Self {
        let res = |s: &String| resolve(&crate::paths::expand_tilde(s));
        Self {
            roots: cfg.allowed_roots.iter().map(res).collect(),
            denied: cfg.denied_paths.iter().map(res).collect(),
            output_dir: crate::paths::expand_tilde(&cfg.output_dir),
            tools: cfg.tools.clone(),
        }
    }

    /// Decides whether `tool` (with intrinsic `risk`) may run.
    pub fn decide(&self, tool: &str, risk: Risk) -> Decision {
        let default = match risk {
            Risk::Read | Risk::Network => Decision::Allow,
            Risk::Write | Risk::Destructive => Decision::Ask,
            Risk::Admin => Decision::Deny,
        };
        let d = self.tools.get(tool).copied().unwrap_or(default);
        match (risk, d) {
            (Risk::Admin, _) => Decision::Deny,
            (Risk::Destructive, Decision::Allow) => Decision::Ask,
            (_, d) => d,
        }
    }

    /// Validates a path for access. Returns the canonical path.
    /// With `must_exist`, a missing path is an error.
    pub fn check_path(&self, p: &Path, must_exist: bool) -> Result<PathBuf, PermissionError> {
        let p = if p.starts_with("~") {
            crate::paths::expand_tilde(&p.to_string_lossy())
        } else {
            p.to_path_buf()
        };
        if !p.is_absolute() {
            return Err(PermissionError::Relative(p));
        }
        let r = resolve(&p);
        if must_exist && !r.exists() {
            return Err(PermissionError::NotFound(p));
        }
        if self.denied.iter().any(|d| r.starts_with(d)) {
            return Err(PermissionError::Protected(r));
        }
        if !self.roots.iter().any(|root| r.starts_with(root)) {
            return Err(PermissionError::OutsideRoots(r));
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy_in(root: &Path) -> Policy {
        let cfg = PolicyConfig {
            allowed_roots: vec![root.join("home").to_string_lossy().into()],
            denied_paths: vec![root.join("home/.ssh").to_string_lossy().into()],
            output_dir: root.join("home/out").to_string_lossy().into(),
            tools: BTreeMap::from([
                ("rm".to_string(), Decision::Allow),
                ("web".to_string(), Decision::Deny),
            ]),
        };
        Policy::from_config(&cfg)
    }

    #[test]
    fn decisions_respect_invariants() {
        let d = tempfile::tempdir().unwrap();
        let p = policy_in(d.path());
        assert_eq!(p.decide("read_file", Risk::Read), Decision::Allow);
        assert_eq!(p.decide("write_document", Risk::Write), Decision::Ask);
        // Configured Allow on a destructive tool is clamped to Ask.
        assert_eq!(p.decide("rm", Risk::Destructive), Decision::Ask);
        assert_eq!(p.decide("web", Risk::Network), Decision::Deny);
        assert_eq!(p.decide("sudo", Risk::Admin), Decision::Deny);
    }

    #[test]
    fn path_sandbox() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::write(home.join("a.txt"), "x").unwrap();
        std::fs::write(home.join(".ssh/id"), "secret").unwrap();
        std::fs::write(d.path().join("outside.txt"), "x").unwrap();
        let p = policy_in(d.path());

        assert!(p.check_path(&home.join("a.txt"), true).is_ok());
        assert!(p.check_path(&home.join("new/file.md"), false).is_ok());
        assert!(matches!(
            p.check_path(&home.join("nope"), true),
            Err(PermissionError::NotFound(_))
        ));
        assert!(matches!(
            p.check_path(&home.join(".ssh/id"), true),
            Err(PermissionError::Protected(_))
        ));
        assert!(matches!(
            p.check_path(&home.join("../outside.txt"), true),
            Err(PermissionError::OutsideRoots(_))
        ));
        assert!(matches!(
            p.check_path(Path::new("rel/x"), false),
            Err(PermissionError::Relative(_))
        ));
    }

    #[test]
    fn symlink_escape_is_blocked() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(d.path().join("secret.txt"), "x").unwrap();
        std::os::unix::fs::symlink(d.path().join("secret.txt"), home.join("link.txt")).unwrap();
        std::os::unix::fs::symlink(d.path(), home.join("dirlink")).unwrap();
        let p = policy_in(d.path());
        assert!(matches!(
            p.check_path(&home.join("link.txt"), true),
            Err(PermissionError::OutsideRoots(_))
        ));
        // Writing a new file through a symlinked directory is also blocked.
        assert!(matches!(
            p.check_path(&home.join("dirlink/new.txt"), false),
            Err(PermissionError::OutsideRoots(_))
        ));
    }

    #[test]
    fn normalize_dotdot() {
        assert_eq!(
            normalize(Path::new("/a/b/../c/./d")),
            PathBuf::from("/a/c/d")
        );
        assert_eq!(normalize(Path::new("/../..")), PathBuf::from("/"));
    }
}
