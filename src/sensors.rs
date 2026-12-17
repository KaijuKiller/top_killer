//! Hardware sensors, as s-tui shows them: every hwmon chip's temperatures,
//! fans, voltages and power, plus the CPU's own temperature and package power.
//!
//! Temperatures and the rest come from `/sys/class/hwmon`. CPU package power
//! comes from the RAPL energy counter in `/sys/class/powercap`, which most
//! kernels only let root read; without it the power graph says so.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Temp,
    Fan,
    Power,
    Volt,
}

/// One sensor value, in °C, RPM, W or V.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub label: String,
    pub kind: Kind,
    pub value: f64,
    /// Temperatures only: where the chip says it gets hot, and critical.
    pub high: Option<f64>,
    pub crit: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub name: String,
    pub readings: Vec<Reading>,
}

#[derive(Clone, Debug, Default)]
pub struct SensorReading {
    pub chips: Vec<Chip>,
    pub cpu_temp: Option<f64>,
    pub cpu_power_w: Option<f64>,
    /// Why there's no CPU power, when there isn't.
    pub power_note: Option<&'static str>,
}

/// Reads the sensors. Lives in the collector thread, because package power is
/// a difference between two energy readings.
pub struct SensorMonitor {
    sys: PathBuf,
    /// Last RAPL energy reading (µJ) and when it was taken.
    rapl_last: Option<(u64, Instant)>,
}

impl SensorMonitor {
    pub fn new() -> Self {
        Self::with_root("/sys")
    }

    pub fn with_root(sys: impl Into<PathBuf>) -> Self {
        SensorMonitor { sys: sys.into(), rapl_last: None }
    }

    pub fn sample(&mut self) -> SensorReading {
        let chips = read_hwmon(&self.sys.join("class/hwmon"));
        let cpu_temp = cpu_temp(&chips);
        let (cpu_power_w, power_note) = self.rapl();
        SensorReading { chips, cpu_temp, cpu_power_w, power_note }
    }

    /// Package power from the RAPL energy counter, in watts.
    fn rapl(&mut self) -> (Option<f64>, Option<&'static str>) {
        let dir = self.sys.join("class/powercap/intel-rapl:0");
        if !dir.exists() {
            return (None, Some("no RAPL power counter"));
        }
        let Some(energy) = read_num::<u64>(dir.join("energy_uj")) else {
            return (None, Some("power needs root (RAPL)"));
        };
        let now = Instant::now();
        let watts = self.rapl_last.and_then(|(last, at)| {
            let secs = now.duration_since(at).as_secs_f64();
            if secs <= 0.0 {
                return None;
            }
            // The counter wraps at max_energy_range_uj.
            let delta = if energy >= last {
                energy - last
            } else {
                read_num::<u64>(dir.join("max_energy_range_uj"))?.saturating_sub(last) + energy
            };
            Some(delta as f64 / 1e6 / secs)
        });
        self.rapl_last = Some((energy, now));
        (watts, None)
    }
}

/// The highest maximum clock of any core, in MHz, from cpufreq.
pub fn max_cpu_mhz(sys: &Path) -> Option<u64> {
    fs::read_dir(sys.join("devices/system/cpu"))
        .ok()?
        .flatten()
        .filter_map(|e| read_num::<u64>(e.path().join("cpufreq/cpuinfo_max_freq")))
        .max()
        .map(|khz| khz / 1000)
        .filter(|mhz| *mhz > 0)
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn read_num<T: std::str::FromStr>(path: impl AsRef<Path>) -> Option<T> {
    read_trim(path)?.parse().ok()
}

/// Every hwmon chip with at least one reading, in hwmon order. Chips that
/// share a name (two NVMe drives) get `#2`, `#3` …
fn read_hwmon(root: &Path) -> Vec<Chip> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    let mut dirs: Vec<(u32, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().strip_prefix("hwmon")?.parse().ok()?;
            Some((n, e.path()))
        })
        .collect();
    dirs.sort();

    let mut chips: Vec<Chip> = Vec::new();
    for (n, dir) in dirs {
        let readings = read_chip(&dir);
        if readings.is_empty() {
            continue;
        }
        let base = read_trim(dir.join("name")).unwrap_or_else(|| format!("hwmon{n}"));
        let same = chips.iter().filter(|c| c.name == base || c.name.starts_with(&format!("{base} #"))).count();
        let name = if same == 0 { base } else { format!("{base} #{}", same + 1) };
        chips.push(Chip { name, readings });
    }
    chips
}

fn read_chip(dir: &Path) -> Vec<Reading> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    // (kind, index, prefix) for each value file found.
    let mut found: Vec<(Kind, u32, String, &'static str)> = Vec::new();
    for e in entries.flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let Some((stem, suffix)) = file.split_once('_') else { continue };
        let suffix: &'static str = match suffix {
            "input" => "input",
            "average" => "average",
            _ => continue,
        };
        let split = stem.find(|c: char| c.is_ascii_digit()).unwrap_or(stem.len());
        let (prefix, idx) = stem.split_at(split);
        let Ok(idx) = idx.parse::<u32>() else { continue };
        let kind = match prefix {
            "temp" => Kind::Temp,
            "fan" => Kind::Fan,
            "power" => Kind::Power,
            "in" => Kind::Volt,
            _ => continue,
        };
        // Power can come as both; the average is steadier.
        if suffix == "input" && kind == Kind::Power && dir.join(format!("{stem}_average")).exists() {
            continue;
        }
        found.push((kind, idx, stem.to_string(), suffix));
    }
    found.sort();

    found
        .into_iter()
        .filter_map(|(kind, idx, stem, suffix)| {
            let raw: f64 = read_num(dir.join(format!("{stem}_{suffix}")))?;
            let scale = match kind {
                Kind::Temp | Kind::Volt => 1e3,
                Kind::Fan => 1.0,
                Kind::Power => 1e6,
            };
            let value = raw / scale;
            // Drivers report placeholders like -273 °C or 255 °C for absent probes.
            if kind == Kind::Temp && !(-40.0..200.0).contains(&value) {
                return None;
            }
            let label = read_trim(dir.join(format!("{stem}_label"))).unwrap_or_else(|| {
                let short = match kind {
                    Kind::Temp => "temp",
                    Kind::Fan => "fan",
                    Kind::Power => "power",
                    Kind::Volt => "in",
                };
                format!("{short}{idx}")
            });
            let limit = |name: &str| {
                read_num::<f64>(dir.join(format!("{stem}_{name}"))).map(|v| v / 1e3).filter(|v| *v > 0.0 && *v < 200.0)
            };
            let (high, crit) = if kind == Kind::Temp { (limit("max"), limit("crit")) } else { (None, None) };
            Some(Reading { label, kind, value, high, crit })
        })
        .collect()
}

/// The CPU's temperature: the package sensor of the CPU's own driver, or the
/// ACPI thermal zone as a last resort.
fn cpu_temp(chips: &[Chip]) -> Option<f64> {
    // (chip name, preferred labels in order; empty means the first temp)
    const PREFERENCES: [(&str, &[&str]); 6] = [
        ("coretemp", &["Package id 0"]),
        ("k10temp", &["Tdie", "Tctl"]),
        ("zenpower", &["Tdie", "Tctl"]),
        ("cpu_thermal", &[]),
        ("soc_thermal", &[]),
        ("acpitz", &[]),
    ];
    for (chip_name, labels) in PREFERENCES {
        let Some(chip) = chips.iter().find(|c| c.name == chip_name) else { continue };
        let temps = || chip.readings.iter().filter(|r| r.kind == Kind::Temp);
        let pick = labels.iter().find_map(|l| temps().find(|r| r.label == *l)).or_else(|| temps().next());
        if let Some(r) = pick {
            return Some(r.value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn write(root: &Path, files: &[(&str, &str)]) {
        for (path, value) in files {
            let p = root.join(path);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, format!("{value}\n")).unwrap();
        }
    }

    fn fake_sys() -> TempDir {
        let dir = TempDir::new();
        write(
            dir.path(),
            &[
                ("class/hwmon/hwmon0/name", "acpitz"),
                ("class/hwmon/hwmon0/temp1_input", "27800"),
                ("class/hwmon/hwmon2/name", "k10temp"),
                ("class/hwmon/hwmon2/temp1_input", "71250"),
                ("class/hwmon/hwmon2/temp1_label", "Tctl"),
                ("class/hwmon/hwmon2/temp3_input", "48000"),
                ("class/hwmon/hwmon2/temp3_label", "Tccd1"),
                ("class/hwmon/hwmon10/name", "nct6798"),
                ("class/hwmon/hwmon10/fan2_input", "1135"),
                ("class/hwmon/hwmon10/in0_input", "1032"),
                ("class/hwmon/hwmon10/temp7_input", "-273000"),
                ("class/hwmon/hwmon10/power1_input", "9000000"),
                ("class/hwmon/hwmon10/power1_average", "8500000"),
                ("class/hwmon/hwmon3/name", "nvme"),
                ("class/hwmon/hwmon3/temp1_input", "38850"),
                ("class/hwmon/hwmon3/temp1_label", "Composite"),
                ("class/hwmon/hwmon3/temp1_max", "81850"),
                ("class/hwmon/hwmon3/temp1_crit", "84850"),
                ("class/hwmon/hwmon4/name", "nvme"),
                ("class/hwmon/hwmon4/temp1_input", "41000"),
                ("class/hwmon/hwmon5/name", "empty"),
            ],
        );
        dir
    }

    #[test]
    fn reads_chips_in_order_with_units_and_limits() {
        let dir = fake_sys();
        let s = SensorMonitor::with_root(dir.path()).sample();
        let names: Vec<&str> = s.chips.iter().map(|c| c.name.as_str()).collect();
        // hwmon10 sorts after hwmon4; the empty chip is left out.
        assert_eq!(names, ["acpitz", "k10temp", "nvme", "nvme #2", "nct6798"]);

        let nvme = &s.chips[2].readings[0];
        assert_eq!(nvme.label, "Composite");
        assert!((nvme.value - 38.85).abs() < 1e-9);
        assert_eq!(nvme.high, Some(81.85));
        assert_eq!(nvme.crit, Some(84.85));

        let board = &s.chips[4].readings;
        let kinds: Vec<(Kind, &str, f64)> = board.iter().map(|r| (r.kind, r.label.as_str(), r.value)).collect();
        // The -273 °C placeholder is dropped and power uses the average.
        assert_eq!(kinds, [(Kind::Fan, "fan2", 1135.0), (Kind::Power, "power1", 8.5), (Kind::Volt, "in0", 1.032)]);
    }

    #[test]
    fn cpu_temperature_prefers_the_cpu_driver() {
        let dir = fake_sys();
        let s = SensorMonitor::with_root(dir.path()).sample();
        assert_eq!(s.cpu_temp, Some(71.25));
        assert_eq!(s.power_note, Some("no RAPL power counter"));
    }

    #[test]
    fn max_clock_from_cpufreq() {
        let dir = TempDir::new();
        write(
            dir.path(),
            &[
                ("devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq", "5200000"),
                ("devices/system/cpu/cpu1/cpufreq/cpuinfo_max_freq", "5700000"),
                ("devices/system/cpu/cpufreq/boost", "1"),
            ],
        );
        assert_eq!(max_cpu_mhz(dir.path()), Some(5700));
        assert_eq!(max_cpu_mhz(&dir.path().join("missing")), None);
    }

    #[test]
    fn rapl_power_is_energy_over_time() {
        let dir = TempDir::new();
        let rapl = "class/powercap/intel-rapl:0";
        write(
            dir.path(),
            &[(&format!("{rapl}/energy_uj"), "1000000"), (&format!("{rapl}/max_energy_range_uj"), "2000000")],
        );
        let mut m = SensorMonitor::with_root(dir.path());
        assert_eq!(m.sample().cpu_power_w, None, "the first read has nothing to compare with");
        // Pretend the last read was a second ago and the counter wrapped.
        m.rapl_last = Some((1_900_000, Instant::now() - std::time::Duration::from_secs(1)));
        write(dir.path(), &[(&format!("{rapl}/energy_uj"), "400000")]);
        let w = m.sample().cpu_power_w.unwrap();
        assert!((w - 0.5).abs() < 0.05, "{w}");
    }
}
