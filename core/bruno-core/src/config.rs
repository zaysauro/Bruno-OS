//! Layered TOML configuration: `/etc/bruno-os/<name>.toml` is read first,
//! then `~/.config/bruno-os/<name>.toml` is merged over it (tables are merged
//! recursively, scalars and arrays replaced).

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

/// Recursively merges `over` into `base`.
pub fn merge(base: &mut toml::Value, over: toml::Value) {
    match (base, over) {
        (toml::Value::Table(b), toml::Value::Table(o)) => {
            for (k, v) in o {
                match b.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        b.insert(k, v);
                    }
                }
            }
        }
        (b, o) => *b = o,
    }
}

fn read_toml(path: &Path) -> Result<Option<toml::Value>> {
    match std::fs::read_to_string(path) {
        Ok(s) => {
            Ok(Some(toml::from_str(&s).with_context(|| {
                format!("invalid TOML in {}", path.display())
            })?))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Loads `name.toml` from the given layers, in order (later wins).
pub fn load_layers<T: DeserializeOwned + Default>(layers: &[PathBuf]) -> Result<T> {
    let mut acc = toml::Value::Table(Default::default());
    let mut found = false;
    for p in layers {
        if let Some(v) = read_toml(p)? {
            merge(&mut acc, v);
            found = true;
        }
    }
    if !found {
        return Ok(T::default());
    }
    acc.try_into()
        .context("configuration does not match the expected schema")
}

/// Loads `name.toml` from the system and user configuration directories.
pub fn load<T: DeserializeOwned + Default>(name: &str) -> Result<T> {
    let file = format!("{name}.toml");
    load_layers(&[
        crate::paths::system_config_dir().join(&file),
        crate::paths::config_dir().join(&file),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Cfg {
        a: Inner,
        list: Vec<String>,
    }
    #[derive(Debug, Default, Deserialize, PartialEq)]
    #[serde(default)]
    struct Inner {
        x: i64,
        y: String,
    }

    #[test]
    fn layers_merge_recursively() {
        let dir = tempfile::tempdir().unwrap();
        let sys = dir.path().join("sys.toml");
        let user = dir.path().join("user.toml");
        std::fs::write(&sys, "list=['a']\n[a]\nx=1\ny='sys'\n").unwrap();
        std::fs::write(&user, "[a]\ny='user'\n").unwrap();
        let c: Cfg = load_layers(&[sys, user, dir.path().join("missing.toml")]).unwrap();
        assert_eq!(c.a.x, 1);
        assert_eq!(c.a.y, "user");
        assert_eq!(c.list, vec!["a"]);
    }

    #[test]
    fn missing_files_give_default() {
        let c: Cfg = load_layers(&[PathBuf::from("/nonexistent/x.toml")]).unwrap();
        assert_eq!(c, Cfg::default());
    }

    #[test]
    fn invalid_toml_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("bad.toml");
        std::fs::write(&p, "[[[").unwrap();
        assert!(load_layers::<Cfg>(&[p]).is_err());
    }
}
