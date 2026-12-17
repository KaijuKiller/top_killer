//! The pages listed in the left-hand menu.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Overview,
    Cpu,
    Memory,
    Disks,
    Network,
    Gpu,
    Sensors,
    Processes,
    About,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Monitor,
    System,
}

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Section::Monitor => "MONITOR",
            Section::System => "SYSTEM",
        }
    }
}

impl Page {
    /// Menu order; an entry's number (1–9) is its shortcut.
    pub const ALL: [Page; 9] = [
        Page::Overview,
        Page::Cpu,
        Page::Memory,
        Page::Disks,
        Page::Network,
        Page::Gpu,
        Page::Sensors,
        Page::Processes,
        Page::About,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Page::Overview => "Overview",
            Page::Cpu => "CPU",
            Page::Memory => "Memory",
            Page::Disks => "Disks",
            Page::Network => "Network",
            Page::Gpu => "GPU",
            Page::Sensors => "Sensors",
            Page::Processes => "Processes",
            Page::About => "About",
        }
    }

    pub fn section(self) -> Section {
        match self {
            Page::Processes | Page::About => Section::System,
            _ => Section::Monitor,
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|p| *p == self).unwrap_or(0)
    }

    /// 1-based shortcut number.
    pub fn number(self) -> usize {
        self.index() + 1
    }

    pub fn from_number(n: usize) -> Option<Self> {
        n.checked_sub(1).and_then(|i| Self::ALL.get(i).copied())
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}
