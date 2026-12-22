//! GPU marketing names from the system's PCI ID database (hwdata / pciutils).

use std::fs;

const PATHS: [&str; 3] = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"];

/// Overrides PATHS, for systems that keep the database elsewhere (NixOS).
const ENV: &str = "TOP_KILLER_PCI_IDS";

/// Name for a vendor/device pair (lowercase hex, no `0x`), if the database has it.
pub fn lookup(vendor: &str, device: &str) -> Option<String> {
    let from_env = std::env::var_os(ENV).and_then(|p| fs::read_to_string(p).ok());
    let text = from_env.or_else(|| PATHS.iter().find_map(|p| fs::read_to_string(p).ok()))?;
    lookup_in(&text, vendor, device)
}

/// Finds the device under its vendor. Prefers the bracketed marketing name:
/// `Navi 31 [Radeon RX 7900 XT/7900 XTX]` → `Radeon RX 7900 XT/7900 XTX`.
pub fn lookup_in(text: &str, vendor: &str, device: &str) -> Option<String> {
    let vendor = vendor.to_ascii_lowercase();
    let device = device.to_ascii_lowercase();
    let mut in_vendor = false;
    for line in text.lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if !line.starts_with('\t') {
            in_vendor = line.get(..4).is_some_and(|v| v.eq_ignore_ascii_case(&vendor));
            continue;
        }
        if !in_vendor || line.starts_with("\t\t") {
            continue;
        }
        let entry = line.trim_start_matches('\t');
        if entry.get(..4).is_some_and(|d| d.eq_ignore_ascii_case(&device)) {
            let name = entry[4..].trim();
            let name = match (name.find('['), name.rfind(']')) {
                (Some(a), Some(b)) if b > a => &name[a + 1..b],
                _ => name,
            };
            return Some(name.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::lookup_in;

    const DB: &str = "# comment\n\
10de  NVIDIA Corporation\n\
\t2704  AD103 [GeForce RTX 4080]\n\
\t\t1043 8888  some subsystem\n\
1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\
\t15bf  Phoenix1\n\
\t744c  Navi 31 [Radeon RX 7900 XT/7900 XTX/7900 GRE/7900M]\n";

    #[test]
    fn finds_names() {
        assert_eq!(lookup_in(DB, "10de", "2704").as_deref(), Some("GeForce RTX 4080"));
        assert_eq!(lookup_in(DB, "1002", "15bf").as_deref(), Some("Phoenix1"));
        assert_eq!(lookup_in(DB, "1002", "2704"), None);
    }
}
