//! AI profiles (LITE / STANDARD / ADVANCED) and model recommendation.

use crate::hardware::Hardware;
use serde::{Deserialize, Serialize};

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub min_ram_gib: u64,
    #[serde(default)]
    pub min_vram_gib: Option<u64>,
    pub chat: String,
    pub embed: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub size_mib: u64,
    pub purpose: String,
    #[serde(default)]
    pub gguf_url: String,
    /// SHA-256 of the GGUF at `gguf_url`, checked after download.
    #[serde(default)]
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Catalog {
    #[serde(rename = "profile")]
    pub profiles: Vec<Profile>,
    #[serde(rename = "model")]
    pub models: Vec<ModelInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Recommendation {
    pub profile: String,
    pub reason: String,
    pub download_mib: u64,
    pub fits_disk: bool,
}

impl Catalog {
    pub fn builtin() -> Self {
        toml::from_str(include_str!("../data/models.toml")).expect("builtin catalog is valid")
    }

    pub fn profile(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }

    pub fn model(&self, id: &str) -> Option<&ModelInfo> {
        self.models.iter().find(|m| m.id == id)
    }

    /// Picks the most capable profile the hardware can run comfortably.
    pub fn recommend(&self, hw: &Hardware) -> Recommendation {
        let ram = hw.mem_total_bytes / GIB;
        // Round up: 15.6 GiB reported for a "16 GB" machine.
        let ram = if hw.mem_total_bytes % GIB > GIB / 2 {
            ram + 1
        } else {
            ram
        };
        let vram = hw.max_vram_bytes() / GIB;
        let (id, reason) = if ram >= 24 || vram >= 12 {
            ("advanced", format!("{ram} GiB RAM, {vram} GiB VRAM"))
        } else if ram >= 8 {
            ("standard", format!("{ram} GiB RAM"))
        } else {
            ("lite", format!("{ram} GiB RAM (menos de 8 GiB)"))
        };
        let p = self.profile(id).expect("profile exists");
        let download_mib: u64 = [&p.chat, &p.embed]
            .iter()
            .filter_map(|m| self.model(m))
            .map(|m| m.size_mib)
            .sum();
        let fits_disk = hw
            .disk_free_bytes
            .map(|f| f / (1024 * 1024) > download_mib + 1024)
            .unwrap_or(true);
        Recommendation {
            profile: id.into(),
            reason,
            download_mib,
            fits_disk,
        }
    }

    /// Resolves the effective profile from configuration (`auto` → recommendation).
    pub fn resolve(&self, configured: &str, hw: &Hardware) -> &Profile {
        if !configured.eq_ignore_ascii_case("auto") {
            if let Some(p) = self.profile(configured) {
                return p;
            }
            tracing::warn!(configured, "unknown profile, falling back to auto");
        }
        let id = self.recommend(hw).profile;
        self.profile(&id).expect("recommended profile exists")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Gpu;

    fn hw(ram_gib: f64, vram_gib: Option<u64>) -> Hardware {
        Hardware {
            cpu_model: "x".into(),
            cpu_threads: 4,
            avx2: true,
            mem_total_bytes: (ram_gib * GIB as f64) as u64,
            mem_available_bytes: 0,
            gpus: vram_gib
                .map(|v| {
                    vec![Gpu {
                        vendor: "amd".into(),
                        card: "card0".into(),
                        vram_bytes: Some(v * GIB),
                    }]
                })
                .unwrap_or_default(),
            disk_free_bytes: Some(100 * GIB),
        }
    }

    #[test]
    fn catalog_is_consistent() {
        let c = Catalog::builtin();
        assert_eq!(c.profiles.len(), 3);
        for p in &c.profiles {
            assert!(c.model(&p.chat).is_some(), "chat model {} missing", p.chat);
            assert!(
                c.model(&p.embed).is_some(),
                "embed model {} missing",
                p.embed
            );
        }
        for m in &c.models {
            if !m.gguf_url.is_empty() {
                assert!(
                    m.sha256.len() == 64 && m.sha256.chars().all(|ch| ch.is_ascii_hexdigit()),
                    "model {} has a download URL but no valid sha256",
                    m.id
                );
            }
        }
    }

    #[test]
    fn recommendations() {
        let c = Catalog::builtin();
        assert_eq!(c.recommend(&hw(4.0, None)).profile, "lite");
        assert_eq!(c.recommend(&hw(7.7, None)).profile, "standard"); // "8 GB" laptop
        assert_eq!(c.recommend(&hw(15.6, None)).profile, "standard");
        assert_eq!(c.recommend(&hw(32.0, None)).profile, "advanced");
        assert_eq!(c.recommend(&hw(16.0, Some(16))).profile, "advanced");
        assert_eq!(c.recommend(&hw(6.0, None)).profile, "lite");
    }

    #[test]
    fn disk_check() {
        let c = Catalog::builtin();
        let mut h = hw(16.0, None);
        h.disk_free_bytes = Some(GIB);
        assert!(!c.recommend(&h).fits_disk);
    }

    #[test]
    fn resolve_respects_config() {
        let c = Catalog::builtin();
        let h = hw(32.0, None);
        assert_eq!(c.resolve("LITE", &h).id, "lite");
        assert_eq!(c.resolve("auto", &h).id, "advanced");
        assert_eq!(c.resolve("bogus", &h).id, "advanced");
    }
}
