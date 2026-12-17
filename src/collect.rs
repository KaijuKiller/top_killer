//! Background sampling. A thread owns the `sysinfo::System`, samples on the
//! refresh interval and sends plain snapshots to the UI, so slow reads never
//! stall drawing.

use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{DiskKind, Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind, Users};

use crate::gpu::{GpuMonitor, GpuReading};
use crate::procs::{self, ProcInfo};
use crate::sensors::{SensorMonitor, SensorReading};

/// One sample of the fast-changing numbers.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    /// Whole-CPU usage, 0–100.
    pub cpu_total: f64,
    /// Usage per logical core, 0–100.
    pub cores: Vec<f64>,
    /// Highest current core clock, in MHz.
    pub freq_mhz: u64,
    pub load: [f64; 3],
    pub mem_used: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// Interfaces, busiest first; loopback left out.
    pub net: Vec<NetIf>,
    pub gpu: GpuReading,
    pub sensors: SensorReading,
    /// Mounted filesystems, in mount-point order.
    pub disks: Vec<DiskInfo>,
    /// Every process, unsorted.
    pub procs: Vec<ProcInfo>,
}

/// One mounted filesystem.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiskInfo {
    /// Block device, e.g. `/dev/nvme0n1p2`.
    pub device: String,
    pub mount: String,
    pub fs: String,
    /// `ssd`, `hdd` or empty when unknown.
    pub kind: &'static str,
    pub removable: bool,
    pub total: u64,
    pub avail: u64,
    /// Bytes per second since the last sample.
    pub read_rate: f64,
    pub write_rate: f64,
    /// Bytes since boot.
    pub read_total: u64,
    pub write_total: u64,
}

impl DiskInfo {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.avail)
    }

    pub fn used_pct(&self) -> f64 {
        pct(self.used(), self.total)
    }
}

/// Read and write across all disks, counting each device once (a btrfs
/// volume mounted three times is still one device).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DiskIo {
    pub read_rate: f64,
    pub write_rate: f64,
    pub read_total: u64,
    pub write_total: u64,
    pub devices: usize,
}

pub fn disk_io(disks: &[DiskInfo]) -> DiskIo {
    let mut seen = std::collections::HashSet::new();
    disks.iter().filter(|d| seen.insert(d.device.as_str())).fold(DiskIo::default(), |io, d| DiskIo {
        read_rate: io.read_rate + d.read_rate,
        write_rate: io.write_rate + d.write_rate,
        read_total: io.read_total + d.read_total,
        write_total: io.write_total + d.write_total,
        devices: io.devices + 1,
    })
}

#[derive(Clone, Debug, Default)]
pub struct NetIf {
    pub name: String,
    /// Bytes per second since the last sample.
    pub rx_rate: f64,
    pub tx_rate: f64,
    pub rx_total: u64,
    pub tx_total: u64,
}

impl Snapshot {
    pub fn mem_pct(&self) -> f64 {
        pct(self.mem_used, self.mem_total)
    }

    pub fn swap_pct(&self) -> f64 {
        pct(self.swap_used, self.swap_total)
    }
}

fn pct(used: u64, total: u64) -> f64 {
    if total == 0 { 0.0 } else { used as f64 * 100.0 / total as f64 }
}

/// Starts the sampler. It stops by itself once the receiver is dropped.
pub fn spawn(interval: Duration) -> color_eyre::Result<Receiver<Snapshot>> {
    let mut sys = System::new()?;
    let (tx, rx) = mpsc::channel();
    // CPU usage is a difference between two reads, so take the first one now.
    sys.refresh_cpu_all();
    let interval = interval.max(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    let mut networks = Networks::new_with_refreshed_list()?;
    let mut users = Users::new_with_refreshed_list()?;
    let mut disks = Disks::new_with_refreshed_list()?;
    thread::Builder::new().name("collector".into()).spawn(move || {
        // NVML is opened here, in the thread that uses it.
        let mut gpus = GpuMonitor::new();
        let mut sensors = SensorMonitor::new();
        let proc_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_tasks()
            .with_user(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::OnlyIfNotSet);
        let mut ticks: u32 = 0;
        let mut last = Instant::now();
        loop {
            thread::sleep(interval);
            sys.refresh_cpu_all();
            sys.refresh_memory();
            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_kind);
            // New users are rare; reread the list now and then.
            ticks = ticks.wrapping_add(1);
            if ticks.is_multiple_of(60) {
                users.refresh();
            }
            networks.refresh(true);
            disks.refresh(true);
            let secs = last.elapsed().as_secs_f64().max(0.001);
            last = Instant::now();
            let mut snap = sample(&sys);
            snap.net = net(&networks, secs);
            snap.disks = disk_list(&disks, secs);
            snap.gpu = gpus.sample();
            snap.sensors = sensors.sample();
            snap.procs = procs::read(&sys, &users, &snap.gpu.procs);
            if tx.send(snap).is_err() {
                break;
            }
        }
    })?;
    Ok(rx)
}

/// "Intel(R) Xeon(R) Processor @ 2.10GHz" → "Intel Xeon",
/// "AMD Ryzen 9 7950X 16-Core Processor" → "AMD Ryzen 9 7950X".
pub fn short_cpu_name(brand: &str) -> String {
    let brand = brand.split(" @").next().unwrap_or(brand);
    brand
        .replace("(R)", "")
        .replace("(TM)", "")
        .split_whitespace()
        .filter(|w| !matches!(*w, "CPU" | "Processor") && !w.ends_with("-Core"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn sample(sys: &System) -> Snapshot {
    let load = System::load_average().map(|l| [l.one, l.five, l.fifteen]).unwrap_or_default();
    Snapshot {
        cpu_total: f64::from(sys.global_cpu_usage()),
        cores: sys.cpus().iter().map(|c| f64::from(c.usage())).collect(),
        freq_mhz: sys.cpus().iter().map(|c| c.frequency()).max().unwrap_or(0),
        load,
        mem_used: sys.used_memory(),
        mem_total: sys.total_memory(),
        swap_used: sys.used_swap(),
        swap_total: sys.total_swap(),
        net: Vec::new(),
        sensors: SensorReading::default(),
        disks: Vec::new(),
        procs: Vec::new(),
        gpu: GpuReading::default(),
    }
}

/// Filesystems people care about: no read-only snap/AppImage images, nothing empty.
fn disk_list(disks: &Disks, secs: f64) -> Vec<DiskInfo> {
    let mut out: Vec<DiskInfo> = disks
        .iter()
        .filter(|d| d.total_space() > 0)
        .filter(|d| !matches!(d.file_system().to_str(), Some("squashfs" | "overlay" | "iso9660")))
        .map(|d| {
            let io = d.usage();
            DiskInfo {
                device: d.name().to_string_lossy().into_owned(),
                mount: d.mount_point().to_string_lossy().into_owned(),
                fs: d.file_system().to_string_lossy().into_owned(),
                kind: match d.kind() {
                    DiskKind::SSD => "ssd",
                    DiskKind::HDD => "hdd",
                    _ => "",
                },
                removable: d.is_removable(),
                total: d.total_space(),
                avail: d.available_space(),
                read_rate: io.read_bytes as f64 / secs,
                write_rate: io.written_bytes as f64 / secs,
                read_total: io.total_read_bytes,
                write_total: io.total_written_bytes,
            }
        })
        .collect();
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.dedup_by(|a, b| a.mount == b.mount);
    out
}

fn net(networks: &Networks, secs: f64) -> Vec<NetIf> {
    let mut list: Vec<NetIf> = networks
        .iter()
        .filter(|(name, _)| name.as_os_str() != "lo")
        .map(|(name, d)| NetIf {
            name: name.to_string_lossy().into_owned(),
            rx_rate: d.received() as f64 / secs,
            tx_rate: d.transmitted() as f64 / secs,
            rx_total: d.total_received(),
            tx_total: d.total_transmitted(),
        })
        .collect();
    list.sort_by(|a, b| (b.rx_total + b.tx_total).cmp(&(a.rx_total + a.tx_total)).then(a.name.cmp(&b.name)));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_io_counts_each_device_once() {
        let d = |device: &str, mount: &str, r: f64| DiskInfo {
            device: device.into(),
            mount: mount.into(),
            read_rate: r,
            read_total: 10,
            ..Default::default()
        };
        let io = disk_io(&[d("/dev/sda2", "/", 100.0), d("/dev/sda2", "/home", 100.0), d("/dev/sdb1", "/data", 5.0)]);
        assert_eq!(io.devices, 2);
        assert_eq!(io.read_rate, 105.0);
        assert_eq!(io.read_total, 20);
        let used = DiskInfo { total: 200, avail: 50, ..Default::default() };
        assert_eq!(used.used(), 150);
        assert_eq!(used.used_pct(), 75.0);
    }

    #[test]
    fn cpu_names() {
        assert_eq!(short_cpu_name("Intel(R) Xeon(R) Processor @ 2.10GHz"), "Intel Xeon");
        assert_eq!(short_cpu_name("AMD Ryzen 9 7950X 16-Core Processor"), "AMD Ryzen 9 7950X");
        assert_eq!(short_cpu_name("Intel(R) Core(TM) i7-8700K CPU @ 3.70GHz"), "Intel Core i7-8700K");
    }

    #[test]
    fn collector_sends_real_samples() {
        let rx = spawn(Duration::from_millis(250)).unwrap();
        let s = rx.recv_timeout(Duration::from_secs(5)).expect("no sample within 5 s");
        assert!(!s.cores.is_empty());
        assert!(s.mem_total > 0 && s.mem_used <= s.mem_total);
        assert!((0.0..=100.0).contains(&s.cpu_total));
    }
}
