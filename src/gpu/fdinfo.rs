//! Per-process GPU use from DRM fdinfo (`/proc/<pid>/fdinfo/<fd>`), the
//! kernel's standard per-client counters. Used for amdgpu.
//!
//! Each open DRM file is a client with a `drm-client-id`. Several fds (and
//! even processes) can share one client, so clients are counted once.
//! Utilisation is the growth of `drm-engine-gfx` nanoseconds over wall time.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use super::GpuProcess;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Client {
    pub driver: String,
    pub pdev: String,
    pub id: u64,
    /// Busy time summed over engines, in ns.
    pub engine_ns: u64,
    pub vram: u64,
}

/// Parses one fdinfo file. `None` if it isn't a DRM client.
pub(super) fn parse(text: &str) -> Option<Client> {
    let mut c = Client::default();
    let mut is_drm = false;
    for line in text.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "drm-driver" => {
                c.driver = value.to_string();
                is_drm = true;
            }
            "drm-pdev" => c.pdev = value.to_string(),
            "drm-client-id" => c.id = value.parse().ok()?,
            k if k.starts_with("drm-engine-") && !k.starts_with("drm-engine-capacity") => {
                c.engine_ns += value.trim_end_matches("ns").trim().parse::<u64>().unwrap_or(0);
            }
            "drm-memory-vram" => c.vram = parse_size(value),
            _ => {}
        }
    }
    is_drm.then_some(c)
}

/// `"123 KiB"` → bytes.
fn parse_size(v: &str) -> u64 {
    let mut parts = v.split_whitespace();
    let n: u64 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
    match parts.next() {
        Some("KiB") => n << 10,
        Some("MiB") => n << 20,
        Some("GiB") => n << 30,
        _ => n,
    }
}

pub(super) fn comm(proc_root: &Path, pid: u32) -> String {
    fs::read_to_string(proc_root.join(pid.to_string()).join("comm"))
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| pid.to_string())
}

#[derive(Default)]
pub(super) struct FdinfoTracker {
    last: HashMap<(String, u64), u64>,
    last_at: Option<Instant>,
}

impl FdinfoTracker {
    /// Clients of the given GPUs (by PCI address), grouped into processes.
    pub fn sample(&mut self, proc_root: &Path, gpus: &[String]) -> Vec<GpuProcess> {
        let now = Instant::now();
        let elapsed_ns = self.last_at.map(|t| now.duration_since(t).as_nanos() as f64);
        let mut seen: HashMap<(String, u64), (u32, Client)> = HashMap::new();
        let Ok(procs) = fs::read_dir(proc_root) else {
            return Vec::new();
        };
        for entry in procs.flatten() {
            let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
                continue;
            };
            let Ok(fds) = fs::read_dir(entry.path().join("fd")) else {
                continue;
            };
            for fd in fds.flatten() {
                // Only DRM device files: cheap readlink before reading fdinfo.
                let Ok(target) = fs::read_link(fd.path()) else {
                    continue;
                };
                if !target.to_string_lossy().starts_with("/dev/dri/") {
                    continue;
                }
                let info = entry.path().join("fdinfo").join(fd.file_name());
                let Some(c) = fs::read_to_string(info).ok().and_then(|t| parse(&t)) else {
                    continue;
                };
                if !gpus.contains(&c.pdev) {
                    continue;
                }
                seen.entry((c.pdev.clone(), c.id)).or_insert((pid, c));
            }
        }

        let mut by_pid: HashMap<(u32, String), GpuProcess> = HashMap::new();
        let mut next_last = HashMap::new();
        for (key, (pid, c)) in seen {
            let util = match (elapsed_ns, self.last.get(&key)) {
                (Some(dt), Some(prev)) if dt > 0.0 => {
                    Some((c.engine_ns.saturating_sub(*prev) as f64 / dt * 100.0).min(100.0))
                }
                _ => None,
            };
            next_last.insert(key, c.engine_ns);
            let p = by_pid.entry((pid, c.pdev.clone())).or_insert_with(|| GpuProcess {
                pid,
                name: comm(proc_root, pid),
                pci: c.pdev.clone(),
                kind: "graphics",
                util: None,
                mem: Some(0),
            });
            if let Some(u) = util {
                p.util = Some(p.util.unwrap_or(0.0) + u);
            }
            p.mem = Some(p.mem.unwrap_or(0) + c.vram);
        }
        self.last = next_last;
        self.last_at = Some(now);
        by_pid.into_values().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "pos:\t0\nflags:\t02100002\nmnt_id:\t26\nino:\t1081\n\
drm-driver:\tamdgpu\ndrm-client-id:\t1104\ndrm-pdev:\t0000:03:00.0\n\
drm-memory-vram:\t214720 KiB\ndrm-memory-gtt:\t8320 KiB\n\
drm-engine-gfx:\t120000000 ns\ndrm-engine-compute:\t5000000 ns\ndrm-engine-capacity-gfx:\t1\n";

    #[test]
    fn parses_amdgpu_fdinfo() {
        let c = parse(SAMPLE).unwrap();
        assert_eq!(c.driver, "amdgpu");
        assert_eq!(c.pdev, "0000:03:00.0");
        assert_eq!(c.id, 1104);
        assert_eq!(c.engine_ns, 125_000_000);
        assert_eq!(c.vram, 214720 << 10);
    }

    #[test]
    fn ignores_non_drm_files() {
        assert!(parse("pos:\t0\nflags:\t02\n").is_none());
    }
}
