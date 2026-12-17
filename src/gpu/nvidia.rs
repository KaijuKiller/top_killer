//! NVIDIA through NVML. The library is opened on first use; if it's missing
//! (no NVIDIA driver) cards are still listed, with a note, and nothing fails.

use std::collections::HashMap;
use std::path::Path;

use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::enums::device::UsedGpuMemory;
use nvml_wrapper::{Device, Nvml};

use super::{GpuProcess, GpuSample, Vendor};

#[derive(Default)]
pub(super) struct Nvidia {
    nvml: Option<Nvml>,
    tried: bool,
    /// Last process-utilisation timestamp seen per GPU, so NVML returns only new samples.
    last_seen: HashMap<String, u64>,
}

impl Nvidia {
    fn nvml(&mut self) -> Option<&Nvml> {
        if !self.tried {
            self.tried = true;
            self.nvml = Nvml::init().ok();
        }
        self.nvml.as_ref()
    }

    pub fn read(&mut self, pci: &str, name: String) -> GpuSample {
        let mut s = GpuSample::empty(pci.to_string(), name, Vendor::Nvidia);
        let Some(nvml) = self.nvml() else {
            s.note = Some("NVML not available (is the NVIDIA driver installed?)".into());
            return s;
        };
        match nvml.device_by_pci_bus_id(pci) {
            Ok(d) => fill(&mut s, &d),
            Err(e) => s.note = Some(format!("NVML: {e}")),
        }
        s
    }

    /// Cards NVML knows that sysfs didn't list (nvidia-drm not loaded).
    pub fn read_unlisted(&mut self) -> Vec<GpuSample> {
        let Some(nvml) = self.nvml() else {
            return Vec::new();
        };
        let count = nvml.device_count().unwrap_or(0);
        (0..count)
            .filter_map(|i| nvml.device_by_index(i).ok())
            .map(|d| {
                let pci = d.pci_info().map(|p| normalize_bus_id(&p.bus_id)).unwrap_or_default();
                let name = d.name().unwrap_or_else(|_| "NVIDIA GPU".into());
                let mut s = GpuSample::empty(pci, name, Vendor::Nvidia);
                fill(&mut s, &d);
                s
            })
            .collect()
    }

    pub fn processes(&mut self, awake: &[String], proc_root: &Path) -> Vec<GpuProcess> {
        if awake.is_empty() {
            return Vec::new();
        }
        self.nvml();
        // Borrow the fields separately so `last_seen` can be read while `nvml` is in use.
        let Some(nvml) = self.nvml.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut seen = Vec::new();
        for pci in awake {
            let Ok(d) = nvml.device_by_pci_bus_id(pci.as_str()) else {
                continue;
            };
            let since = self.last_seen.get(pci).copied();
            let utils = d.process_utilization_stats(since).unwrap_or_default();
            if let Some(ts) = utils.iter().map(|u| u.timestamp).max() {
                seen.push((pci.clone(), ts));
            }
            let util_of =
                |pid: u32| utils.iter().filter(|u| u.pid == pid).map(|u| f64::from(u.sm_util)).reduce(f64::max);
            let lists = [
                ("compute", d.running_compute_processes().unwrap_or_default()),
                ("graphics", d.running_graphics_processes().unwrap_or_default()),
            ];
            for (kind, list) in lists {
                for p in list {
                    let mem = match p.used_gpu_memory {
                        UsedGpuMemory::Used(b) => Some(b),
                        UsedGpuMemory::Unavailable => None,
                    };
                    out.push(GpuProcess {
                        pid: p.pid,
                        name: super::fdinfo::comm(proc_root, p.pid),
                        pci: pci.clone(),
                        kind,
                        util: util_of(p.pid),
                        mem,
                    });
                }
            }
        }
        self.last_seen.extend(seen);
        out
    }
}

fn fill(s: &mut GpuSample, d: &Device) {
    if let Ok(u) = d.utilization_rates() {
        s.util = Some(f64::from(u.gpu));
    }
    if let Ok(m) = d.memory_info() {
        s.mem_used = Some(m.used);
        s.mem_total = Some(m.total);
    }
    s.temp_c = d.temperature(TemperatureSensor::Gpu).ok().map(f64::from);
    s.power_w = d.power_usage().ok().map(|mw| f64::from(mw) / 1000.0);
    s.power_cap_w = d.enforced_power_limit().ok().map(|mw| f64::from(mw) / 1000.0);
    s.fan_pct = d.fan_speed(0).ok().map(f64::from);
    s.core_mhz = d.clock_info(Clock::Graphics).ok();
    s.mem_mhz = d.clock_info(Clock::Memory).ok();
    s.enc = d.encoder_utilization().ok().map(|e| f64::from(e.utilization));
    s.dec = d.decoder_utilization().ok().map(|e| f64::from(e.utilization));
}

/// NVML writes `00000000:01:00.0`; sysfs writes `0000:01:00.0`.
fn normalize_bus_id(id: &str) -> String {
    let id = id.to_ascii_lowercase();
    match id.split_once(':') {
        Some((domain, rest)) if domain.len() > 4 => {
            format!("{}:{rest}", &domain[domain.len() - 4..])
        }
        _ => id,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bus_ids() {
        assert_eq!(super::normalize_bus_id("00000000:01:00.0"), "0000:01:00.0");
        assert_eq!(super::normalize_bus_id("0000:0A:00.0"), "0000:0a:00.0");
    }
}
