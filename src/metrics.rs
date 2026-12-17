//! What the UI keeps between samples: the latest snapshot and the histories
//! the graphs draw.

use std::collections::{HashMap, VecDeque};

use crate::collect::Snapshot;

/// Samples kept per graph. Enough for a 400-column braille graph (2 per cell).
pub const HISTORY_LEN: usize = 800;

/// A fixed-size ring of values, oldest first. Percent histories are clamped
/// to 0–100; rate histories (bytes per second) only to ≥ 0.
#[derive(Clone, Debug)]
pub struct History {
    values: VecDeque<f64>,
    cap: usize,
    max: f64,
}

impl History {
    pub fn new(cap: usize) -> Self {
        History { values: VecDeque::with_capacity(cap), cap, max: 100.0 }
    }

    pub fn rate(cap: usize) -> Self {
        History { max: f64::INFINITY, ..Self::new(cap) }
    }

    pub fn push(&mut self, v: f64) {
        if self.values.len() == self.cap {
            self.values.pop_front();
        }
        let v = if v.is_finite() { v } else { 0.0 };
        self.values.push_back(v.clamp(0.0, self.max));
    }

    /// The newest `n` values, oldest first.
    pub fn last(&self, n: usize) -> impl Iterator<Item = f64> + '_ {
        self.values.iter().skip(self.values.len().saturating_sub(n)).copied()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.values.len()
    }
}

/// Download and upload rates of one interface.
#[derive(Clone, Debug)]
pub struct NetHistory {
    pub rx: History,
    pub tx: History,
}

/// Utilisation and VRAM use of one GPU.
#[derive(Clone, Debug)]
pub struct GpuHistory {
    pub util: History,
    pub mem: History,
}

#[derive(Debug)]
pub struct Metrics {
    pub now: Option<Snapshot>,
    pub cpu: History,
    pub mem: History,
    pub swap: History,
    /// Highest core clock in MHz, CPU temperature in °C, package power in W.
    pub freq: History,
    pub cpu_temp: History,
    pub cpu_power: History,
    /// Read and write bytes per second across all disks.
    pub disk_read: History,
    pub disk_write: History,
    /// Keyed by interface name.
    pub net: HashMap<String, NetHistory>,
    /// Keyed by PCI address.
    pub gpu: HashMap<String, GpuHistory>,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            now: None,
            cpu: History::new(HISTORY_LEN),
            mem: History::new(HISTORY_LEN),
            swap: History::new(HISTORY_LEN),
            freq: History::rate(HISTORY_LEN),
            cpu_temp: History::new(HISTORY_LEN),
            cpu_power: History::rate(HISTORY_LEN),
            disk_read: History::rate(HISTORY_LEN),
            disk_write: History::rate(HISTORY_LEN),
            net: HashMap::new(),
            gpu: HashMap::new(),
        }
    }
}

impl Metrics {
    pub fn update(&mut self, s: Snapshot) {
        self.cpu.push(s.cpu_total);
        self.mem.push(s.mem_pct());
        self.swap.push(s.swap_pct());
        self.freq.push(s.freq_mhz as f64);
        let io = crate::collect::disk_io(&s.disks);
        self.disk_read.push(io.read_rate);
        self.disk_write.push(io.write_rate);
        // Missing sensors leave their graphs empty rather than drawing zeros.
        if let Some(t) = s.sensors.cpu_temp {
            self.cpu_temp.push(t);
        }
        if let Some(w) = s.sensors.cpu_power_w {
            self.cpu_power.push(w);
        }
        for n in &s.net {
            let h = self
                .net
                .entry(n.name.clone())
                .or_insert_with(|| NetHistory { rx: History::rate(HISTORY_LEN), tx: History::rate(HISTORY_LEN) });
            h.rx.push(n.rx_rate);
            h.tx.push(n.tx_rate);
        }
        // Interfaces and GPUs that went away stop taking memory.
        self.net.retain(|name, _| s.net.iter().any(|n| &n.name == name));
        for g in &s.gpu.gpus {
            let h = self
                .gpu
                .entry(g.pci.clone())
                .or_insert_with(|| GpuHistory { util: History::new(HISTORY_LEN), mem: History::new(HISTORY_LEN) });
            // A sleeping card is idle, not unknown.
            let idle = if g.awake { None } else { Some(0.0) };
            h.util.push(g.util.or(idle).unwrap_or(0.0));
            h.mem.push(g.mem_pct().or(idle).unwrap_or(0.0));
        }
        self.gpu.retain(|pci, _| s.gpu.gpus.iter().any(|g| &g.pci == pci));
        self.now = Some(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_keeps_the_newest() {
        let mut h = History::new(3);
        for v in [10.0, 20.0, 30.0, 40.0, 150.0] {
            h.push(v);
        }
        assert_eq!(h.len(), 3);
        assert_eq!(h.last(2).collect::<Vec<_>>(), vec![40.0, 100.0]);
        assert_eq!(h.last(10).count(), 3);
    }

    #[test]
    fn rates_are_not_capped_at_100() {
        let mut h = History::rate(4);
        h.push(5e6);
        h.push(-1.0);
        h.push(f64::NAN);
        assert_eq!(h.last(3).collect::<Vec<_>>(), vec![5e6, 0.0, 0.0]);
    }

    #[test]
    fn per_device_histories_follow_the_snapshot() {
        use crate::collect::NetIf;
        let mut m = Metrics::default();
        let mut s = Snapshot {
            net: vec![NetIf { name: "eth0".into(), rx_rate: 1000.0, ..Default::default() }],
            ..Default::default()
        };
        m.update(s.clone());
        assert_eq!(m.net["eth0"].rx.last(1).next(), Some(1000.0));
        s.net[0].name = "wlan0".into();
        m.update(s);
        assert!(!m.net.contains_key("eth0"));
        assert!(m.net.contains_key("wlan0"));
    }
}
