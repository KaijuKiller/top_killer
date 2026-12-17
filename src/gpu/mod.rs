//! GPUs from both vendors behind one shape.
//!
//! Cards are found in `/sys/class/drm`. AMD cards are read from amdgpu's sysfs
//! files; NVIDIA cards through NVML, which is loaded at run time so machines
//! without the NVIDIA driver still work. A card whose PCI runtime power state
//! is `suspended` (a sleeping laptop dGPU) is reported but not queried, because
//! querying it would wake it up and drain the battery.

mod amd;
mod fdinfo;
mod nvidia;
pub mod pciids;

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Nvidia,
    Amd,
}

/// One reading of one GPU. Anything the driver doesn't report is `None`.
#[derive(Clone, Debug)]
pub struct GpuSample {
    /// PCI address, e.g. `0000:01:00.0`. Stable across samples.
    pub pci: String,
    pub name: String,
    pub vendor: Vendor,
    /// False while the card is runtime-suspended and deliberately not polled.
    pub awake: bool,
    /// Set when the card was found but its driver interface can't be read.
    pub note: Option<String>,
    pub util: Option<f64>,
    pub mem_used: Option<u64>,
    pub mem_total: Option<u64>,
    pub temp_c: Option<f64>,
    pub power_w: Option<f64>,
    pub power_cap_w: Option<f64>,
    pub fan_pct: Option<f64>,
    pub core_mhz: Option<u32>,
    pub mem_mhz: Option<u32>,
    pub enc: Option<f64>,
    pub dec: Option<f64>,
}

impl GpuSample {
    pub(crate) fn empty(pci: String, name: String, vendor: Vendor) -> Self {
        GpuSample {
            pci,
            name,
            vendor,
            awake: true,
            note: None,
            util: None,
            mem_used: None,
            mem_total: None,
            temp_c: None,
            power_w: None,
            power_cap_w: None,
            fan_pct: None,
            core_mhz: None,
            mem_mhz: None,
            enc: None,
            dec: None,
        }
    }

    pub fn mem_pct(&self) -> Option<f64> {
        match (self.mem_used, self.mem_total) {
            (Some(u), Some(t)) if t > 0 => Some(u as f64 * 100.0 / t as f64),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct GpuProcess {
    pub pid: u32,
    pub name: String,
    /// PCI address of the GPU it runs on.
    pub pci: String,
    pub kind: &'static str,
    pub util: Option<f64>,
    pub mem: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct GpuReading {
    pub gpus: Vec<GpuSample>,
    pub procs: Vec<GpuProcess>,
}

/// A GPU found in sysfs.
#[derive(Clone, Debug)]
struct Card {
    pci: String,
    vendor: Vendor,
    device_id: String,
    dev: PathBuf,
}

/// Reads all GPUs. Lives in the collector thread.
pub struct GpuMonitor {
    sys: PathBuf,
    proc: PathBuf,
    nvidia: nvidia::Nvidia,
    amd_procs: fdinfo::FdinfoTracker,
}

impl GpuMonitor {
    pub fn new() -> Self {
        Self::with_roots("/sys", "/proc")
    }

    /// Roots are parameters so tests can point at a fake tree.
    pub fn with_roots(sys: impl Into<PathBuf>, proc: impl Into<PathBuf>) -> Self {
        GpuMonitor {
            sys: sys.into(),
            proc: proc.into(),
            nvidia: nvidia::Nvidia::default(),
            amd_procs: fdinfo::FdinfoTracker::default(),
        }
    }

    pub fn sample(&mut self) -> GpuReading {
        let cards = find_cards(&self.sys);
        let mut out = GpuReading::default();
        let mut nvidia_awake = Vec::new();
        for card in &cards {
            let name = card_name(card);
            if !is_awake(&card.dev) {
                let mut s = GpuSample::empty(card.pci.clone(), name, card.vendor);
                s.awake = false;
                out.gpus.push(s);
                continue;
            }
            match card.vendor {
                Vendor::Amd => out.gpus.push(amd::read(card, name)),
                Vendor::Nvidia => {
                    nvidia_awake.push(card.pci.clone());
                    out.gpus.push(self.nvidia.read(&card.pci, name));
                }
            }
        }
        // No nvidia-drm module loaded: NVML may still see cards that sysfs doesn't name.
        if !cards.iter().any(|c| c.vendor == Vendor::Nvidia) {
            out.gpus.extend(self.nvidia.read_unlisted());
            nvidia_awake.extend(out.gpus.iter().filter(|g| g.vendor == Vendor::Nvidia).map(|g| g.pci.clone()));
        }
        out.procs.extend(self.nvidia.processes(&nvidia_awake, &self.proc));
        let amd_awake: Vec<String> =
            cards.iter().filter(|c| c.vendor == Vendor::Amd && is_awake(&c.dev)).map(|c| c.pci.clone()).collect();
        if !amd_awake.is_empty() {
            out.procs.extend(self.amd_procs.sample(&self.proc, &amd_awake));
        }
        out.procs.sort_by(|a, b| b.util.unwrap_or(0.0).total_cmp(&a.util.unwrap_or(0.0)).then(b.mem.cmp(&a.mem)));
        out
    }
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn read_num<T: std::str::FromStr>(path: impl AsRef<Path>) -> Option<T> {
    read_trim(path)?.parse().ok()
}

fn find_cards(sys: &Path) -> Vec<Card> {
    let drm = sys.join("class/drm");
    let Ok(entries) = fs::read_dir(&drm) else {
        return Vec::new();
    };
    let mut cards: Vec<Card> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            // card0, card1 … (not card0-DP-1 connectors)
            if !name.starts_with("card") || !name[4..].chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let dev = drm.join(&name).join("device");
            let vendor = match read_trim(dev.join("vendor"))?.as_str() {
                "0x10de" => Vendor::Nvidia,
                "0x1002" => Vendor::Amd,
                _ => return None,
            };
            // `device` links to the PCI device, whose folder name is the address.
            let pci = fs::canonicalize(&dev)
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .filter(|n| n.contains(':'))
                .or_else(|| {
                    read_trim(dev.join("uevent"))?
                        .lines()
                        .find_map(|l| l.strip_prefix("PCI_SLOT_NAME=").map(String::from))
                })?;
            let device_id = read_trim(dev.join("device")).unwrap_or_default();
            Some(Card { pci, vendor, device_id, dev })
        })
        .collect();
    cards.sort_by(|a, b| a.pci.cmp(&b.pci));
    cards.dedup_by(|a, b| a.pci == b.pci);
    cards
}

fn is_awake(dev: &Path) -> bool {
    read_trim(dev.join("power/runtime_status")).as_deref() != Some("suspended")
}

fn card_name(card: &Card) -> String {
    if let Some(n) = read_trim(card.dev.join("product_name")) {
        return n;
    }
    let (vid, brand) = match card.vendor {
        Vendor::Nvidia => ("10de", "NVIDIA"),
        Vendor::Amd => ("1002", "AMD"),
    };
    let did = card.device_id.trim_start_matches("0x");
    match pciids::lookup(vid, did) {
        Some(n) => format!("{brand} {n}"),
        None => format!("{brand} GPU [{did}]"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a fake sysfs with one awake AMD card and one sleeping NVIDIA card.
    pub(crate) fn fake_sys() -> tempdir::TempDir {
        let dir = tempdir::TempDir::new();
        let root = dir.path();
        let amd = root.join("class/drm/card0/device");
        fs::create_dir_all(amd.join("hwmon/hwmon3")).unwrap();
        fs::create_dir_all(amd.join("power")).unwrap();
        for (f, v) in [
            ("vendor", "0x1002"),
            ("device", "0x744c"),
            ("uevent", "DRIVER=amdgpu\nPCI_SLOT_NAME=0000:03:00.0"),
            ("product_name", "Radeon RX 7900 XTX"),
            ("gpu_busy_percent", "42"),
            ("mem_info_vram_used", "4294967296"),
            ("mem_info_vram_total", "25769803776"),
            ("power/runtime_status", "active"),
            ("hwmon/hwmon3/temp1_input", "61000"),
            ("hwmon/hwmon3/power1_average", "187000000"),
            ("hwmon/hwmon3/power1_cap", "339000000"),
            ("hwmon/hwmon3/pwm1", "102"),
            ("hwmon/hwmon3/freq1_input", "2482000000"),
            ("hwmon/hwmon3/freq2_input", "1249000000"),
        ] {
            fs::write(amd.join(f), v).unwrap();
        }
        fs::create_dir_all(root.join("class/drm/card0-DP-1")).unwrap();
        let nv = root.join("class/drm/card1/device");
        fs::create_dir_all(nv.join("power")).unwrap();
        for (f, v) in [
            ("vendor", "0x10de"),
            ("device", "0x2704"),
            ("uevent", "DRIVER=nvidia\nPCI_SLOT_NAME=0000:01:00.0"),
            ("power/runtime_status", "suspended"),
        ] {
            fs::write(nv.join(f), v).unwrap();
        }
        dir
    }

    #[test]
    fn finds_cards_and_skips_connectors() {
        let dir = fake_sys();
        let cards = find_cards(dir.path());
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].pci, "0000:01:00.0");
        assert_eq!(cards[0].vendor, Vendor::Nvidia);
        assert_eq!(cards[1].pci, "0000:03:00.0");
    }

    #[test]
    fn reads_amd_and_leaves_sleeping_nvidia_alone() {
        let dir = fake_sys();
        let mut mon = GpuMonitor::with_roots(dir.path(), dir.path().join("no-proc"));
        let r = mon.sample();
        let nv = r.gpus.iter().find(|g| g.vendor == Vendor::Nvidia).unwrap();
        assert!(!nv.awake);
        assert!(nv.util.is_none());
        let amd = r.gpus.iter().find(|g| g.vendor == Vendor::Amd).unwrap();
        assert!(amd.awake);
        assert_eq!(amd.name, "Radeon RX 7900 XTX");
        assert_eq!(amd.util, Some(42.0));
        assert_eq!(amd.mem_used, Some(4 << 30));
        assert_eq!(amd.temp_c, Some(61.0));
        assert_eq!(amd.power_w, Some(187.0));
        assert_eq!(amd.power_cap_w, Some(339.0));
        assert_eq!(amd.fan_pct.map(|f| f.round()), Some(40.0));
        assert_eq!(amd.core_mhz, Some(2482));
        assert_eq!(amd.mem_mhz, Some(1249));
    }

    /// A self-deleting temporary directory, to avoid a dependency for tests.
    pub(crate) mod tempdir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};

        pub struct TempDir(PathBuf);

        impl TempDir {
            pub fn new() -> Self {
                static N: AtomicUsize = AtomicUsize::new(0);
                let p = std::env::temp_dir().join(format!(
                    "top_killer-test-{}-{}",
                    std::process::id(),
                    N.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&p).unwrap();
                TempDir(p)
            }
            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
