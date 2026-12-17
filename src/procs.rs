//! Processes: what the collector reads for each one, and the Processes
//! page's view of them (sort, filter, selection, signals).

use std::cell::Cell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use sysinfo::{ProcessStatus, System, Users};

use crate::gpu::GpuProcess;

/// One process, as the table shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProcInfo {
    pub pid: u32,
    pub user: String,
    pub name: String,
    /// The full command line, or empty for kernel threads.
    pub cmd: String,
    /// One-letter state, as in `ps`: R running, S sleeping, D disk wait, Z zombie …
    pub state: char,
    pub threads: u32,
    /// CPU use as `top` shows it: 100 per busy core.
    pub cpu: f64,
    /// Resident memory in bytes.
    pub mem: u64,
    /// Summed over every GPU the process uses.
    pub gpu: Option<f64>,
    pub vram: Option<u64>,
}

/// Reads every process (not threads) from a refreshed `System`.
pub fn read(sys: &System, users: &Users, gpu: &[GpuProcess]) -> Vec<ProcInfo> {
    let mut by_pid: HashMap<u32, (Option<f64>, Option<u64>)> = HashMap::new();
    for g in gpu {
        let e = by_pid.entry(g.pid).or_default();
        e.0 = add(e.0, g.util);
        e.1 = add(e.1, g.mem);
    }
    sys.processes()
        .values()
        .filter(|p| p.thread_kind().is_none())
        .map(|p| {
            let pid = p.pid().as_u32();
            let (gpu, vram) = by_pid.get(&pid).copied().unwrap_or_default();
            ProcInfo {
                pid,
                user: p
                    .user_id()
                    .map(|uid| users.get_user_by_id(uid).map_or_else(|| uid.to_string(), |u| u.name().to_string()))
                    .unwrap_or_default(),
                name: p.name().to_string_lossy().into_owned(),
                cmd: p.cmd().iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" "),
                state: state_letter(p.status()),
                threads: p.tasks().map_or(1, |t| t.len().max(1) as u32),
                cpu: f64::from(p.cpu_usage()),
                mem: p.memory(),
                gpu,
                vram,
            }
        })
        .collect()
}

fn add<T: std::ops::Add<Output = T>>(a: Option<T>, b: Option<T>) -> Option<T> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a + b),
        (a, b) => a.or(b),
    }
}

fn state_letter(s: ProcessStatus) -> char {
    match s {
        ProcessStatus::Run => 'R',
        ProcessStatus::Sleep => 'S',
        ProcessStatus::Idle => 'I',
        ProcessStatus::UninterruptibleDiskSleep => 'D',
        ProcessStatus::Zombie => 'Z',
        ProcessStatus::Stop => 'T',
        ProcessStatus::Tracing => 't',
        ProcessStatus::Dead => 'X',
        _ => '?',
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortKey {
    Cpu,
    Mem,
    Gpu,
    Vram,
    Pid,
    Name,
    User,
}

impl SortKey {
    const ALL: [SortKey; 7] =
        [SortKey::Cpu, SortKey::Mem, SortKey::Gpu, SortKey::Vram, SortKey::Pid, SortKey::Name, SortKey::User];

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|k| *k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Cpu => "cpu",
            SortKey::Mem => "mem",
            SortKey::Gpu => "gpu",
            SortKey::Vram => "vram",
            SortKey::Pid => "pid",
            SortKey::Name => "name",
            SortKey::User => "user",
        }
    }

    /// Numbers sort biggest first; names and PIDs from the start.
    fn descending(self) -> bool {
        matches!(self, SortKey::Cpu | SortKey::Mem | SortKey::Gpu | SortKey::Vram)
    }
}

/// A signal the user can send from the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sig {
    Term,
    Kill,
}

impl Sig {
    pub fn name(self) -> &'static str {
        match self {
            Sig::Term => "SIGTERM",
            Sig::Kill => "SIGKILL",
        }
    }
}

/// The Processes page's state.
#[derive(Debug)]
pub struct ProcView {
    pub sort: SortKey,
    pub reverse: bool,
    pub filter: String,
    /// True while `/` is taking typed text.
    pub filtering: bool,
    /// The selected process, followed by PID as the order changes.
    pub selected: Option<u32>,
    sel_idx: usize,
    /// Asking whether to signal this process: (pid, name).
    pub confirm: Option<(u32, String)>,
    /// The result of the last signal, shown for a few seconds.
    pub message: Option<(String, Instant)>,
    /// Set while drawing: rows the table shows, and its scroll offset.
    pub page_rows: Cell<usize>,
    pub offset: Cell<usize>,
}

impl Default for ProcView {
    fn default() -> Self {
        ProcView {
            sort: SortKey::Cpu,
            reverse: false,
            filter: String::new(),
            filtering: false,
            selected: None,
            sel_idx: 0,
            confirm: None,
            message: None,
            page_rows: Cell::new(20),
            offset: Cell::new(0),
        }
    }
}

impl ProcView {
    /// The processes to show, filtered and sorted.
    pub fn visible<'a>(&self, procs: &'a [ProcInfo]) -> Vec<&'a ProcInfo> {
        let needle = self.filter.to_lowercase();
        let mut list: Vec<&ProcInfo> = procs
            .iter()
            .filter(|p| {
                needle.is_empty()
                    || p.pid.to_string() == needle
                    || p.name.to_lowercase().contains(&needle)
                    || p.cmd.to_lowercase().contains(&needle)
                    || p.user.to_lowercase().contains(&needle)
            })
            .collect();
        let key = self.sort;
        list.sort_by(|a, b| {
            let ord = match key {
                SortKey::Cpu => a.cpu.total_cmp(&b.cpu),
                SortKey::Mem => a.mem.cmp(&b.mem),
                SortKey::Gpu => a.gpu.unwrap_or(-1.0).total_cmp(&b.gpu.unwrap_or(-1.0)),
                SortKey::Vram => a.vram.cmp(&b.vram),
                SortKey::Pid => a.pid.cmp(&b.pid),
                SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                SortKey::User => a.user.cmp(&b.user),
            };
            let ord = if key.descending() != self.reverse { ord.reverse() } else { ord };
            ord.then(a.pid.cmp(&b.pid))
        });
        list
    }

    /// Where the selection is drawn in `list`: like `sync`, without changing anything.
    pub fn index_in(&self, list: &[&ProcInfo]) -> Option<usize> {
        if list.is_empty() {
            return None;
        }
        Some(
            self.selected
                .and_then(|pid| list.iter().position(|p| p.pid == pid))
                .unwrap_or(self.sel_idx.min(list.len() - 1)),
        )
    }

    /// Where the selection is in `list`, keeping the same process selected
    /// while it's there and the same row when it's gone.
    pub fn sync(&mut self, list: &[&ProcInfo]) -> Option<usize> {
        if list.is_empty() {
            self.selected = None;
            return None;
        }
        let idx = self
            .selected
            .and_then(|pid| list.iter().position(|p| p.pid == pid))
            .unwrap_or(self.sel_idx.min(list.len() - 1));
        self.sel_idx = idx;
        self.selected = Some(list[idx].pid);
        Some(idx)
    }

    /// Moves the selection by `delta` rows (clamped).
    pub fn step(&mut self, list: &[&ProcInfo], delta: isize) {
        let Some(idx) = self.sync(list) else { return };
        let new = idx.saturating_add_signed(delta).min(list.len() - 1);
        self.sel_idx = new;
        self.selected = Some(list[new].pid);
    }

    pub fn select_at(&mut self, list: &[&ProcInfo], idx: usize) {
        if let Some(p) = list.get(idx.min(list.len().saturating_sub(1))) {
            self.sel_idx = idx.min(list.len() - 1);
            self.selected = Some(p.pid);
        }
    }

    pub fn set_sort(&mut self, key: SortKey) {
        if self.sort == key {
            self.reverse = !self.reverse;
        } else {
            self.sort = key;
            self.reverse = false;
        }
    }

    pub fn say(&mut self, msg: String) {
        self.message = Some((msg, Instant::now()));
    }

    /// The last signal's result, while it's recent.
    pub fn current_message(&self) -> Option<&str> {
        self.message.as_ref().filter(|(_, at)| at.elapsed() < Duration::from_secs(4)).map(|(m, _)| m.as_str())
    }
}

/// Sends a signal to a process. Errors come back as text for the status line.
pub fn send_signal(pid: u32, sig: Sig) -> Result<(), String> {
    let pid = libc::pid_t::try_from(pid).map_err(|_| "bad pid".to_string())?;
    if pid <= 1 {
        return Err("refusing to signal pid 0 or 1".into());
    }
    let signo = match sig {
        Sig::Term => libc::SIGTERM,
        Sig::Kill => libc::SIGKILL,
    };
    // SAFETY: kill(2) takes plain integers and has no memory effects.
    let rc = unsafe { libc::kill(pid, signo) };
    if rc == 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, name: &str, cpu: f64, mem: u64) -> ProcInfo {
        ProcInfo { pid, name: name.into(), user: "me".into(), cpu, mem, ..Default::default() }
    }

    fn pids(list: &[&ProcInfo]) -> Vec<u32> {
        list.iter().map(|p| p.pid).collect()
    }

    #[test]
    fn sorts_and_filters() {
        let procs = vec![p(10, "firefox", 30.0, 900), p(20, "Xorg", 5.0, 300), p(30, "fish", 30.0, 10)];
        let mut v = ProcView::default();
        assert_eq!(pids(&v.visible(&procs)), [10, 30, 20], "cpu, biggest first, ties by pid");
        v.set_sort(SortKey::Mem);
        assert_eq!(pids(&v.visible(&procs)), [10, 20, 30]);
        v.set_sort(SortKey::Mem);
        assert!(v.reverse);
        assert_eq!(pids(&v.visible(&procs)), [30, 20, 10]);
        v.set_sort(SortKey::Name);
        assert_eq!(pids(&v.visible(&procs)), [10, 30, 20], "names ignore case: firefox, fish, Xorg");
        v.filter = "FI".into();
        assert_eq!(pids(&v.visible(&procs)), [10, 30]);
        v.filter = "20".into();
        assert_eq!(pids(&v.visible(&procs)), [20], "a number matches the pid exactly");
    }

    #[test]
    fn selection_follows_the_process() {
        let mut procs = vec![p(1, "a", 50.0, 0), p(2, "b", 40.0, 0), p(3, "c", 30.0, 0)];
        let mut v = ProcView::default();
        let list = v.visible(&procs);
        v.step(&list, 1);
        assert_eq!(v.selected, Some(2));
        // b becomes busiest: still selected, now on row 0.
        procs[1].cpu = 90.0;
        let list = v.visible(&procs);
        assert_eq!(v.sync(&list), Some(0));
        // b exits: the selection stays on row 0.
        procs.remove(1);
        let list = v.visible(&procs);
        assert_eq!(v.sync(&list), Some(0));
        assert_eq!(v.selected, Some(1));
        v.step(&list, 100);
        assert_eq!(v.selected, Some(3));
        v.step(&list, -100);
        assert_eq!(v.selected, Some(1));
    }

    #[test]
    fn gpu_use_is_summed_per_process() {
        assert_eq!(add(Some(2.0), Some(3.0)), Some(5.0));
        assert_eq!(add(None, Some(3u64)), Some(3));
        assert_eq!(add::<u64>(None, None), None);
    }

    #[test]
    fn will_not_signal_init() {
        assert!(send_signal(1, Sig::Term).is_err());
        assert!(send_signal(0, Sig::Term).is_err());
    }

    #[test]
    fn reads_this_process() {
        let mut sys = System::new().unwrap();
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let users = Users::new_with_refreshed_list().unwrap();
        let me = std::process::id();
        let procs = read(&sys, &users, &[]);
        let this = procs.iter().find(|p| p.pid == me).expect("this test process is listed");
        assert!(this.mem > 0);
        assert!(this.threads >= 1);
    }
}
