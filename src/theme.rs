//! Colour roles and the built-in themes.
//!
//! Everything on screen is coloured by role (Entropy_OS style guide, F1),
//! never by a literal colour, so a theme only swaps the values.

use ratatui::style::Color;
use ratatui::widgets::BorderType;

/// Which built-in theme is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    /// Entropy, calm: the default.
    Entropy,
    /// Entropy Bright: louder values, heavy focus borders, badge titles.
    EntropyBright,
    /// The original look: dark grey with a colour per pane, like btop.
    Classic,
}

impl ThemeKind {
    pub const ALL: [ThemeKind; 3] = [ThemeKind::Entropy, ThemeKind::EntropyBright, ThemeKind::Classic];

    /// The name used in the config file and the status bar.
    pub fn name(self) -> &'static str {
        match self {
            ThemeKind::Entropy => "entropy",
            ThemeKind::EntropyBright => "entropy bright",
            ThemeKind::Classic => "classic",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|k| *k == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn theme(self) -> Theme {
        match self {
            ThemeKind::Entropy => Theme::entropy(),
            ThemeKind::EntropyBright => Theme::entropy_bright(),
            ThemeKind::Classic => Theme::classic(),
        }
    }
}

/// The panes that can carry their own colour (Classic gives each one a hue).
#[derive(Clone, Copy, Debug)]
pub enum PaneKind {
    Cpu,
    Memory,
    Network,
    Gpu,
    Processes,
    Sensors,
    #[allow(dead_code)]
    Power,
    About,
    Other,
}

// Some roles (raised, ok/warn/error, the graph ramp) are for the collectors and
// graphs that come next.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct Theme {
    pub kind: ThemeKind,
    pub bg: Color,
    pub surface: Color,
    pub raised: Color,
    /// Unfocused borders and separators.
    pub border: Color,
    pub fg: Color,
    pub dim: Color,
    pub muted: Color,
    /// Focus, headers, active row. Not for small body text.
    pub accent: Color,
    /// Highlights and hot values.
    pub bright: Color,
    /// Brackets, numbers, secondary accent.
    pub mid: Color,
    /// Top bar and status bar background.
    pub bar: Color,
    /// Selected row without focus.
    pub select: Color,
    /// Text drawn on an `accent` fill.
    pub on_accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub error: Color,
    /// Graph colours from low to high.
    pub ramp: [Color; 3],
    /// Per-pane title colours. `None` means every pane uses `accent`.
    pub pane_colors: Option<PaneColors>,
    /// Bright themes draw heavy focus borders and badge titles.
    pub bright_details: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PaneColors {
    pub cpu: Color,
    pub memory: Color,
    pub network: Color,
    pub gpu: Color,
    pub processes: Color,
    pub sensors: Color,
    pub power: Color,
    pub about: Color,
    pub other: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Theme {
    pub fn entropy() -> Self {
        Theme {
            kind: ThemeKind::Entropy,
            bg: rgb(0x0b0a0a),
            surface: rgb(0x110e0f),
            raised: rgb(0x1c1819),
            border: rgb(0x8a1420),
            fg: rgb(0xd8d0d0),
            dim: rgb(0xaa9fa1),
            muted: rgb(0x857b7d),
            accent: rgb(0xd41f2f),
            bright: rgb(0xff3d4f),
            mid: rgb(0x8a1420),
            bar: rgb(0x3b0a10),
            select: rgb(0x3b0a10),
            on_accent: rgb(0xffffff),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            ramp: [rgb(0x8a1420), rgb(0xd41f2f), rgb(0xff3d4f)],
            pane_colors: None,
            bright_details: false,
        }
    }

    pub fn entropy_bright() -> Self {
        Theme {
            kind: ThemeKind::EntropyBright,
            bg: rgb(0x080404),
            surface: rgb(0x0e0002),
            raised: rgb(0x241214),
            border: rgb(0x5a141e),
            fg: rgb(0xece2e2),
            dim: rgb(0xc0acac),
            muted: rgb(0x877070),
            accent: rgb(0xe11622),
            bright: rgb(0xff4e4e),
            mid: rgb(0xa8101b),
            bar: rgb(0x7d0c12),
            select: rgb(0x5a0a12),
            on_accent: rgb(0xffffff),
            ok: rgb(0x78c878),
            warn: rgb(0xf0aa3c),
            error: rgb(0xff4e4e),
            ramp: [rgb(0xa8101b), rgb(0xe11622), rgb(0xff4e4e)],
            pane_colors: None,
            bright_details: true,
        }
    }

    pub fn classic() -> Self {
        Theme {
            kind: ThemeKind::Classic,
            bg: rgb(0x0b0e14),
            surface: rgb(0x11161e),
            raised: rgb(0x1f2630),
            border: rgb(0x2d333b),
            fg: rgb(0xc9d1d9),
            dim: rgb(0x8b949e),
            muted: rgb(0x8b949e),
            accent: rgb(0x3fb950),
            bright: rgb(0xf85149),
            mid: rgb(0x8b949e),
            bar: rgb(0x11161e),
            select: rgb(0x1c2a3a),
            on_accent: rgb(0x0b0e14),
            ok: rgb(0x3fb950),
            warn: rgb(0xd29922),
            error: rgb(0xf85149),
            ramp: [rgb(0x3fb950), rgb(0xd29922), rgb(0xf85149)],
            pane_colors: Some(PaneColors {
                cpu: rgb(0x7ee787),
                memory: rgb(0xe3b341),
                network: rgb(0xbc8cff),
                gpu: rgb(0xffa657),
                processes: rgb(0x79c0ff),
                sensors: rgb(0xff7b72),
                power: rgb(0xbc8cff),
                about: rgb(0x58a6ff),
                other: rgb(0x8b949e),
            }),
            bright_details: false,
        }
    }

    /// Title colour of a pane.
    pub fn pane_title(&self, pane: PaneKind) -> Color {
        match &self.pane_colors {
            None => self.accent,
            Some(c) => match pane {
                PaneKind::Cpu => c.cpu,
                PaneKind::Memory => c.memory,
                PaneKind::Network => c.network,
                PaneKind::Gpu => c.gpu,
                PaneKind::Processes => c.processes,
                PaneKind::Sensors => c.sensors,
                PaneKind::Power => c.power,
                PaneKind::About => c.about,
                PaneKind::Other => c.other,
            },
        }
    }

    /// Border colour of a pane. Entropy: only the focused pane is red.
    /// Classic: every pane wears its own colour.
    pub fn pane_border(&self, pane: PaneKind, focused: bool) -> Color {
        match (&self.pane_colors, focused) {
            (Some(_), _) => self.pane_title(pane),
            (None, true) => self.accent,
            (None, false) => self.border,
        }
    }

    pub fn border_type(&self, focused: bool) -> BorderType {
        if focused && self.bright_details {
            BorderType::Thick
        } else {
            BorderType::Plain
        }
    }

    /// Fill colour of a meter. Entropy keeps red as the only strong colour
    /// (`bright` when hot); Classic goes green → yellow → red.
    pub fn meter_color(&self, pct: f64) -> Color {
        match (&self.pane_colors, pct >= 75.0) {
            (Some(_), _) => self.level(pct),
            (None, true) => self.bright,
            (None, false) => self.accent,
        }
    }

    /// Colour for a 0–100 value on a graph or meter.
    pub fn level(&self, pct: f64) -> Color {
        if pct >= 75.0 {
            self.ramp[2]
        } else if pct >= 40.0 {
            self.ramp[1]
        } else {
            self.ramp[0]
        }
    }
}
