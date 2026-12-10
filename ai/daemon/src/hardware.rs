//! Hardware detection used to recommend an AI profile.
//! Everything is read from /proc and /sys; parsing is pure and unit-tested.

use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Gpu {
    pub vendor: String,
    pub card: String,
    /// Dedicated VRAM in bytes, when it can be determined.
    pub vram_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Hardware {
    pub cpu_model: String,
    pub cpu_threads: usize,
    pub avx2: bool,
    pub mem_total_bytes: u64,
    pub mem_available_bytes: u64,
    pub gpus: Vec<Gpu>,
    /// Free bytes on the filesystem that stores models.
    pub disk_free_bytes: Option<u64>,
}

impl Hardware {
    pub fn max_vram_bytes(&self) -> u64 {
        self.gpus
            .iter()
            .filter_map(|g| g.vram_bytes)
            .max()
            .unwrap_or(0)
    }
}

/// Parses `/proc/meminfo` → (MemTotal, MemAvailable) in bytes.
pub fn parse_meminfo(s: &str) -> (u64, u64) {
    let field = |name: &str| {
        s.lines()
            .find(|l| l.starts_with(name))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|kib| kib * 1024)
            .unwrap_or(0)
    };
    let total = field("MemTotal:");
    let avail = field("MemAvailable:");
    (total, if avail == 0 { total } else { avail })
}

/// Parses `/proc/cpuinfo` → (model name, logical threads, avx2).
pub fn parse_cpuinfo(s: &str) -> (String, usize, bool) {
    let model = s
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_string())
        .unwrap_or_else(|| "unknown".into());
    let threads = s
        .lines()
        .filter(|l| l.starts_with("processor"))
        .count()
        .max(1);
    let avx2 = s
        .lines()
        .find(|l| l.starts_with("flags"))
        .map(|l| l.split_whitespace().any(|f| f == "avx2"))
        .unwrap_or(false);
    (model, threads, avx2)
}

pub fn vendor_name(id: &str) -> &'static str {
    match id.trim().to_ascii_lowercase().as_str() {
        "0x10de" => "nvidia",
        "0x1002" => "amd",
        "0x8086" => "intel",
        "0x1af4" | "0x1234" | "0x15ad" => "virtual",
        _ => "other",
    }
}

/// Scans a `/sys/class/drm`-like directory for GPUs.
pub fn scan_gpus(drm: &Path) -> Vec<Gpu> {
    let mut gpus = Vec::new();
    let Ok(entries) = std::fs::read_dir(drm) else {
        return gpus;
    };
    let mut names: Vec<_> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    for name in names {
        // Only primary nodes: card0, card1 (not card0-HDMI-A-1).
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = drm.join(&name).join("device");
        let Ok(vendor) = std::fs::read_to_string(dev.join("vendor")) else {
            continue;
        };
        let vram_bytes = std::fs::read_to_string(dev.join("mem_info_vram_total"))
            .ok()
            .and_then(|v| v.trim().parse().ok());
        gpus.push(Gpu {
            vendor: vendor_name(&vendor).into(),
            card: name,
            vram_bytes,
        });
    }
    gpus
}

/// NVIDIA does not expose VRAM in sysfs; ask nvidia-smi when present.
fn nvidia_vram() -> Option<u64> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    let mib: u64 = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()?;
    Some(mib * 1024 * 1024)
}

pub fn disk_free(path: &Path) -> Option<u64> {
    use std::ffi::CString;
    let mut p = path.to_path_buf();
    while !p.exists() {
        p = p.parent()?.to_path_buf();
    }
    let c = CString::new(p.to_string_lossy().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c` is a valid NUL-terminated path and `st` is a valid out-pointer.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    (rc == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

pub fn detect(models_dir: &Path) -> Hardware {
    let (mem_total_bytes, mem_available_bytes) =
        parse_meminfo(&std::fs::read_to_string("/proc/meminfo").unwrap_or_default());
    let (cpu_model, cpu_threads, avx2) =
        parse_cpuinfo(&std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default());
    let mut gpus = scan_gpus(Path::new("/sys/class/drm"));
    if gpus
        .iter()
        .any(|g| g.vendor == "nvidia" && g.vram_bytes.is_none())
    {
        let v = nvidia_vram();
        for g in gpus.iter_mut().filter(|g| g.vendor == "nvidia") {
            g.vram_bytes = v;
        }
    }
    Hardware {
        cpu_model,
        cpu_threads,
        avx2,
        mem_total_bytes,
        mem_available_bytes,
        gpus,
        disk_free_bytes: disk_free(models_dir),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo() {
        let s = "MemTotal:       16303428 kB\nMemFree:  1000 kB\nMemAvailable:   12000000 kB\n";
        assert_eq!(parse_meminfo(s), (16303428 * 1024, 12000000 * 1024));
        assert_eq!(parse_meminfo("MemTotal: 1 kB\n"), (1024, 1024));
    }

    #[test]
    fn cpuinfo() {
        let s = "processor\t: 0\nmodel name\t: AMD Ryzen 7\nflags\t\t: fpu sse avx2 fma\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7\n";
        assert_eq!(parse_cpuinfo(s), ("AMD Ryzen 7".into(), 2, true));
        assert_eq!(parse_cpuinfo(""), ("unknown".into(), 1, false));
    }

    #[test]
    fn gpu_scan() {
        let d = tempfile::tempdir().unwrap();
        for (card, vendor, vram) in [
            ("card0", "0x8086\n", None),
            ("card1", "0x1002\n", Some("17163091968\n")),
        ] {
            let dev = d.path().join(card).join("device");
            std::fs::create_dir_all(&dev).unwrap();
            std::fs::write(dev.join("vendor"), vendor).unwrap();
            if let Some(v) = vram {
                std::fs::write(dev.join("mem_info_vram_total"), v).unwrap();
            }
        }
        std::fs::create_dir_all(d.path().join("card0-HDMI-A-1")).unwrap();
        let g = scan_gpus(d.path());
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].vendor, "intel");
        assert_eq!(g[1].vram_bytes, Some(17163091968));
    }

    #[test]
    fn detect_on_this_machine() {
        let h = detect(Path::new("/"));
        assert!(h.mem_total_bytes > 0);
        assert!(h.cpu_threads >= 1);
        assert!(h.disk_free_bytes.is_some());
    }
}
