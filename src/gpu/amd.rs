//! amdgpu through sysfs: `/sys/class/drm/cardN/device/…` and its hwmon.

use std::fs;
use std::path::{Path, PathBuf};

use super::{Card, GpuSample, read_num};

pub(super) fn read(card: &Card, name: String) -> GpuSample {
    let dev = &card.dev;
    let mut s = GpuSample::empty(card.pci.clone(), name, card.vendor);
    s.util = read_num::<f64>(dev.join("gpu_busy_percent"));
    s.mem_used = read_num(dev.join("mem_info_vram_used"));
    s.mem_total = read_num(dev.join("mem_info_vram_total"));
    if let Some(hw) = hwmon(dev) {
        s.temp_c = read_num::<f64>(hw.join("temp1_input")).map(|m| m / 1000.0);
        // Newer kernels report power1_input; older ones power1_average. Both µW.
        s.power_w =
            read_num::<f64>(hw.join("power1_average")).or_else(|| read_num(hw.join("power1_input"))).map(|uw| uw / 1e6);
        s.power_cap_w = read_num::<f64>(hw.join("power1_cap")).map(|uw| uw / 1e6);
        s.fan_pct = read_num::<f64>(hw.join("pwm1")).map(|p| p * 100.0 / 255.0);
        // freq1 is the shader clock, freq2 the memory clock, both in Hz.
        s.core_mhz = read_num::<u64>(hw.join("freq1_input")).map(|hz| (hz / 1_000_000) as u32);
        s.mem_mhz = read_num::<u64>(hw.join("freq2_input")).map(|hz| (hz / 1_000_000) as u32);
    }
    if s.util.is_none() && s.mem_total.is_none() {
        s.note = Some("amdgpu sysfs not readable".into());
    }
    s
}

fn hwmon(dev: &Path) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = fs::read_dir(dev.join("hwmon")).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.into_iter().next()
}
