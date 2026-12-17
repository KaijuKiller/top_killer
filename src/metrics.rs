//! What the UI keeps between samples: the latest snapshot and the histories
//! the graphs draw.

use std::collections::VecDeque;

use crate::collect::Snapshot;

/// Samples kept per graph. Enough for a 400-column braille graph (2 per cell).
pub const HISTORY_LEN: usize = 800;

/// A fixed-size ring of 0–100 values, oldest first.
#[derive(Clone, Debug)]
pub struct History {
    values: VecDeque<f64>,
    cap: usize,
}

impl History {
    pub fn new(cap: usize) -> Self {
        History { values: VecDeque::with_capacity(cap), cap }
    }

    pub fn push(&mut self, v: f64) {
        if self.values.len() == self.cap {
            self.values.pop_front();
        }
        self.values.push_back(v.clamp(0.0, 100.0));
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

#[derive(Debug)]
pub struct Metrics {
    pub now: Option<Snapshot>,
    pub cpu: History,
    pub mem: History,
    pub swap: History,
}

impl Default for Metrics {
    fn default() -> Self {
        Metrics {
            now: None,
            cpu: History::new(HISTORY_LEN),
            mem: History::new(HISTORY_LEN),
            swap: History::new(HISTORY_LEN),
        }
    }
}

impl Metrics {
    pub fn update(&mut self, s: Snapshot) {
        self.cpu.push(s.cpu_total);
        self.mem.push(s.mem_pct());
        self.swap.push(s.swap_pct());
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
}
