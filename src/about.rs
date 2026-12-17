//! System information for the About page, collected once at start-up.

use std::fs;
use std::path::Path;

use sysinfo::System;

#[derive(Clone, Debug, Default)]
pub struct AboutInfo {
    pub user: String,
    pub host: String,
    /// `ID` from /etc/os-release, used to pick the logo.
    pub os_id: String,
    pub fields: Vec<(&'static str, String)>,
}

impl AboutInfo {
    pub fn collect(sys: &System) -> Self {
        let os = OsRelease::read();
        let mut fields = Vec::new();
        let mut push = |k: &'static str, v: Option<String>| {
            if let Some(v) = v.filter(|v| !v.trim().is_empty()) {
                fields.push((k, v));
            }
        };

        push("OS", Some(format!("{} {}", os.pretty_name, System::cpu_arch())));
        push("Host", read_trim("/sys/devices/virtual/dmi/id/product_name"));
        push("Kernel", System::kernel_version().ok());
        push("Uptime", Some(format_uptime(System::uptime().unwrap_or(0))));
        push("Packages", package_counts());
        push("Shell", std::env::var("SHELL").ok().map(|s| basename(&s)));
        push("WM / DE", desktop());
        push("Terminal", terminal());
        push("CPU", cpu(sys));
        for gpu in gpus() {
            push("GPU", Some(gpu));
        }
        push(
            "Memory",
            Some(format!("{} / {}", gib(sys.used_memory()), gib(sys.total_memory()))),
        );

        AboutInfo {
            user: std::env::var("USER").unwrap_or_else(|_| "user".into()),
            host: System::host_name().unwrap_or_else(|_| "localhost".into()),
            os_id: os.id,
            fields,
        }
    }
}

struct OsRelease {
    id: String,
    pretty_name: String,
}

impl OsRelease {
    fn read() -> Self {
        let text = fs::read_to_string("/etc/os-release")
            .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
            .unwrap_or_default();
        let get = |key: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
                .map(|v| v.trim().trim_matches('"').to_string())
        };
        OsRelease {
            id: get("ID").unwrap_or_else(|| "linux".into()),
            pretty_name: get("PRETTY_NAME").or_else(|| get("NAME")).unwrap_or_else(|| "Linux".into()),
        }
    }
}

fn read_trim(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn basename(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_string()
}

pub fn format_uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3_600 % 24, secs / 60 % 60);
    let plural = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (d, h) {
        (0, 0) => plural(m, "min"),
        (0, _) => format!("{}, {}", plural(h, "hour"), plural(m, "min")),
        _ => format!("{}, {}", plural(d, "day"), plural(h, "hour")),
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / 1024f64.powi(3))
}

fn count_dir(path: &str) -> usize {
    fs::read_dir(path).map(|d| d.count()).unwrap_or(0)
}

fn package_counts() -> Option<String> {
    let mut parts = Vec::new();
    let pacman = count_dir("/var/lib/pacman/local").saturating_sub(1); // minus ALPM_DB_VERSION
    if pacman > 0 {
        parts.push(format!("{pacman} (pacman)"));
    }
    let dpkg = read_trim("/var/lib/dpkg/status")
        .map(|s| s.lines().filter(|l| l.starts_with("Package: ")).count())
        .unwrap_or(0);
    if dpkg > 0 {
        parts.push(format!("{dpkg} (dpkg)"));
    }
    let flatpak = count_dir("/var/lib/flatpak/app");
    if flatpak > 0 {
        parts.push(format!("{flatpak} (flatpak)"));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn desktop() -> Option<String> {
    let name = std::env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| std::env::var("DESKTOP_SESSION"))
        .ok()?;
    let session = if std::env::var_os("WAYLAND_DISPLAY").is_some() { " (Wayland)" } else { "" };
    Some(format!("{name}{session}"))
}

fn terminal() -> Option<String> {
    std::env::var("TERM_PROGRAM").or_else(|_| std::env::var("TERM")).ok()
}

fn cpu(sys: &System) -> Option<String> {
    let cpus = sys.cpus();
    let first = cpus.first()?;
    let brand = first.brand().trim();
    let ghz = cpus.iter().map(|c| c.frequency()).max().unwrap_or(0) as f64 / 1000.0;
    // Some brands already end in "@ 2.30GHz"; only add a speed when they don't.
    let speed = if ghz > 0.0 && !brand.contains('@') { format!(" @ {ghz:.2} GHz") } else { String::new() };
    Some(format!("{brand} ({}){speed}", cpus.len()))
}

/// GPU names from the DRM devices. Proper marketing names come later (pci-ids);
/// for now NVIDIA's driver file and amdgpu's `product_name` are used where present.
fn gpus() -> Vec<String> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/class/drm") else { return out };
    let mut cards: Vec<_> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("card") && !n.contains('-'))
        .collect();
    cards.sort();
    for card in cards {
        let dev = format!("/sys/class/drm/{card}/device");
        let vendor = read_trim(format!("{dev}/vendor")).unwrap_or_default();
        let device = read_trim(format!("{dev}/device")).unwrap_or_default();
        let name = match vendor.as_str() {
            "0x10de" => nvidia_model().unwrap_or_else(|| format!("NVIDIA GPU [{device}]")),
            "0x1002" => read_trim(format!("{dev}/product_name"))
                .unwrap_or_else(|| format!("AMD GPU [{device}]")),
            "0x8086" => format!("Intel GPU [{device}]"),
            _ => continue,
        };
        out.push(name);
    }
    out
}

fn nvidia_model() -> Option<String> {
    let dir = fs::read_dir("/proc/driver/nvidia/gpus").ok()?.flatten().next()?;
    let info = fs::read_to_string(dir.path().join("information")).ok()?;
    info.lines()
        .find_map(|l| l.strip_prefix("Model:"))
        .map(|m| m.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::format_uptime;

    #[test]
    fn uptime_text() {
        assert_eq!(format_uptime(59), "0 mins");
        assert_eq!(format_uptime(3_660), "1 hour, 1 min");
        assert_eq!(format_uptime(3 * 86_400 + 4 * 3_600), "3 days, 4 hours");
    }
}
