//! Colour roles and the built-in themes.
//!
//! Everything on screen is coloured by role (Entropy_OS style guide, F1),
//! never by a literal colour, so a theme only swaps the values.

use ratatui::style::Color;
use ratatui::widgets::BorderType;

/// The style guide's six colour families (F2). Each comes calm and Bright.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Entropy,
    Cobalt,
    Emerald,
    Amber,
    Amethyst,
    Mono,
}

impl Family {
    pub const ALL: [Family; 6] =
        [Family::Entropy, Family::Cobalt, Family::Emerald, Family::Amber, Family::Amethyst, Family::Mono];

    pub fn name(self) -> &'static str {
        match self {
            Family::Entropy => "entropy",
            Family::Cobalt => "cobalt",
            Family::Emerald => "emerald",
            Family::Amber => "amber",
            Family::Amethyst => "amethyst",
            Family::Mono => "mono",
        }
    }
}

/// Which theme is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeKind {
    /// One of the six families; `bright` turns on Bright values and details.
    Std { family: Family, bright: bool },
    /// Follows the desktop palette (A4); calm Entropy where there is none.
    System,
    /// The original look: dark grey with a colour per pane, like btop.
    Classic,
}

impl ThemeKind {
    #[cfg(test)]
    pub const ENTROPY: ThemeKind = ThemeKind::Std { family: Family::Entropy, bright: false };

    /// Every theme in the order `t` steps through them: the families, each
    /// calm then Bright, then System, then Classic.
    pub fn all() -> Vec<ThemeKind> {
        let mut v: Vec<_> = Family::ALL
            .into_iter()
            .flat_map(|family| [false, true].map(|bright| ThemeKind::Std { family, bright }))
            .collect();
        v.extend([ThemeKind::System, ThemeKind::Classic]);
        v
    }

    /// The name used in the config file and the status bar ("cobalt bright").
    pub fn name(self) -> String {
        match self {
            ThemeKind::Std { family, bright: false } => family.name().to_string(),
            ThemeKind::Std { family, bright: true } => format!("{} bright", family.name()),
            ThemeKind::System => "system".to_string(),
            ThemeKind::Classic => "classic".to_string(),
        }
    }

    /// Reads a theme name; the guide's old names (crimson, ocean, forest,
    /// violet) are accepted as aliases.
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        let (base, bright) = match name.strip_suffix(" bright") {
            Some(base) => (base.trim(), true),
            None => (name.as_str(), false),
        };
        let base = match base {
            "crimson" => "entropy",
            "ocean" => "cobalt",
            "forest" => "emerald",
            "violet" => "amethyst",
            b => b,
        };
        let want = if bright { format!("{base} bright") } else { base.to_string() };
        Self::all().into_iter().find(|k| k.name() == want)
    }

    pub fn next(self) -> Self {
        let all = Self::all();
        let i = all.iter().position(|k| *k == self).unwrap_or(0);
        all[(i + 1) % all.len()]
    }

    pub fn theme(self) -> Theme {
        match self {
            ThemeKind::Std { family, bright } => Theme::family(family, bright),
            ThemeKind::System => Theme::system(),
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
    Power,
    About,
    Disks,
}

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
    pub disks: Color,
}

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// White or near-black text for an `accent` fill, whichever reads better
/// (light accents such as Amber and Mono need dark text).
fn on(accent: u32) -> Color {
    let (white, black) = (rgb(0xffffff), rgb(0x0b0a0a));
    if contrast(white, rgb(accent)) >= contrast(black, rgb(accent)) { white } else { black }
}

/// WCAG contrast ratio between two RGB colours (1 to 21).
fn contrast(a: Color, b: Color) -> f64 {
    let lum = |c: Color| {
        let Color::Rgb(r, g, b) = c else { return 0.0 };
        let lin = |v: u8| {
            let v = v as f64 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// Where the desktop palette lives (A4), in the order they are tried.
fn system_paths() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")));
    if let Some(dir) = config {
        v.push(dir.join("entropy/palette.toml"));
    }
    v.push("/etc/entropy/theme/palette.toml".into());
    v
}

/// The coloured part of a family: bright, accent, mid, bar, select.
struct Hues {
    bright: u32,
    accent: u32,
    mid: u32,
    bar: u32,
    select: u32,
}

/// Values from the style guide's F1 table and F2 swatches. Calm themes share
/// Entropy's neutrals; Bright ones use each family's tinted ground.
fn hues(family: Family, bright: bool) -> Hues {
    let h = |bright, accent, mid, bar, select| Hues { bright, accent, mid, bar, select };
    match (family, bright) {
        (Family::Entropy, false) => h(0xff3d4f, 0xd41f2f, 0x8a1420, 0x3b0a10, 0x3b0a10),
        (Family::Entropy, true) => h(0xff4e4e, 0xe11622, 0xa8101b, 0x7d0c12, 0x5a0a12),
        (Family::Cobalt, false) => h(0x6fa3ff, 0x2f6fd4, 0x1f468a, 0x0a1a3b, 0x0a1a3b),
        (Family::Cobalt, true) => h(0x5aa0ff, 0x2f6fe0, 0x1f4fa8, 0x163a7d, 0x0c2456),
        (Family::Emerald, false) => h(0x7fd88a, 0x3f9e4a, 0x24642c, 0x0e2a12, 0x0e2a12),
        (Family::Emerald, true) => h(0x4ee08a, 0x16b85a, 0x10883f, 0x0c6430, 0x0a4a28),
        (Family::Amber, false) => h(0xf2c063, 0xe0a43a, 0x8a5a14, 0x3b2608, 0x3b2608),
        (Family::Amber, true) => h(0xffb04e, 0xe8891a, 0xa8600f, 0x7d460b, 0x5a3208),
        (Family::Amethyst, false) => h(0xc48aff, 0x9a4fd4, 0x5a248a, 0x260a3b, 0x260a3b),
        (Family::Amethyst, true) => h(0xc07cff, 0x9a3ee6, 0x6e24a8, 0x521a7d, 0x36105a),
        (Family::Mono, false) => h(0xece6e6, 0xb5abac, 0x3d3638, 0x1e1b1c, 0x1e1b1c),
        (Family::Mono, true) => h(0xffffff, 0xc8c8c8, 0x909090, 0x686868, 0x3a3a3a),
    }
}

/// Bright grounds: (bg, surface, fg), from the swatches and the icon themes.
fn bright_ground(family: Family) -> (u32, u32, u32) {
    match family {
        Family::Entropy => (0x080404, 0x0e0002, 0xece2e2),
        Family::Cobalt => (0x04060a, 0x00040e, 0xe2e6ec),
        Family::Emerald => (0x040804, 0x000e04, 0xe2ece4),
        Family::Amber => (0x080604, 0x0e0800, 0xece6e2),
        Family::Amethyst => (0x060408, 0x08000e, 0xe8e2ec),
        Family::Mono => (0x050505, 0x0a0a0a, 0xe6e6e6),
    }
}

impl Theme {
    pub fn entropy() -> Self {
        Self::family(Family::Entropy, false)
    }

    pub fn family(family: Family, bright: bool) -> Self {
        let c = hues(family, bright);
        let mut t = Theme {
            kind: ThemeKind::Std { family, bright },
            bg: rgb(0x0b0a0a),
            surface: rgb(0x110e0f),
            raised: rgb(0x1c1819),
            border: rgb(c.mid),
            fg: rgb(0xd8d0d0),
            dim: rgb(0xaa9fa1),
            muted: rgb(0x857b7d),
            accent: rgb(c.accent),
            bright: rgb(c.bright),
            mid: rgb(c.mid),
            bar: rgb(c.bar),
            select: rgb(c.select),
            on_accent: on(c.accent),
            ok: rgb(0x7fa36b),
            warn: rgb(0xd9a441),
            error: rgb(0xd27891),
            ramp: [rgb(c.mid), rgb(c.accent), rgb(c.bright)],
            pane_colors: None,
            bright_details: bright,
        };
        if bright {
            let (bg, surface, fg) = bright_ground(family);
            t.bg = rgb(bg);
            t.surface = rgb(surface);
            t.fg = rgb(fg);
            t.ok = rgb(0x78c878);
            t.warn = rgb(0xf0aa3c);
            if family == Family::Entropy {
                t.raised = rgb(0x241214);
                t.border = rgb(0x5a141e);
                t.dim = rgb(0xc0acac);
                t.muted = rgb(0x877070);
                t.error = rgb(0xff4e4e);
            } else {
                t.raised = rgb(0x1c1a1a);
                t.border = rgb(c.select);
                t.dim = rgb(0xbab4b4);
                t.muted = rgb(0x878080);
            }
        }
        t
    }

    /// The desktop's palette (A4): the user's, else the system default, else
    /// calm Entropy. Read again when Settings sends SIGUSR1.
    pub fn system() -> Self {
        let mut t = system_paths()
            .into_iter()
            .find_map(|p| std::fs::read_to_string(p).ok())
            .map(|text| Self::from_palette(&text))
            .unwrap_or_else(Self::entropy);
        t.kind = ThemeKind::System;
        t
    }

    /// Maps palette.toml keys onto the roles. Unknown keys are ignored;
    /// missing ones keep calm Entropy's (or Entropy Bright's) values.
    pub fn from_palette(text: &str) -> Self {
        let table: toml::Table = text.parse().unwrap_or_default();
        let get = |section: &str, key: &str| -> Option<Color> {
            let hex = table.get(section)?.get(key)?.as_str()?;
            let hex = u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).ok()?;
            Some(rgb(hex))
        };
        let bright = table.get("meta").and_then(|m| m.get("bright")).and_then(|b| b.as_bool()).unwrap_or(false);
        let mut t = Self::family(Family::Entropy, bright);
        let roles: [(&mut Color, &str, &str); 15] = [
            (&mut t.bg, "bg", "base"),
            (&mut t.surface, "bg", "surface"),
            (&mut t.raised, "bg", "raised"),
            (&mut t.border, "bg", "line"),
            (&mut t.fg, "fg", "primary"),
            (&mut t.dim, "fg", "secondary"),
            (&mut t.muted, "fg", "muted"),
            (&mut t.accent, "red", "primary"),
            (&mut t.bright, "red", "bright"),
            (&mut t.mid, "red", "mid"),
            (&mut t.bar, "red", "dim"),
            (&mut t.select, "red", "deep"),
            (&mut t.ok, "status", "ok"),
            (&mut t.warn, "status", "warn"),
            (&mut t.error, "status", "error"),
        ];
        for (slot, section, key) in roles {
            if let Some(c) = get(section, key) {
                *slot = c;
            }
        }
        t.ramp = [t.mid, t.accent, t.bright];
        if let Color::Rgb(r, g, b) = t.accent {
            t.on_accent = on(u32::from_be_bytes([0, r, g, b]));
        }
        t
    }

    /// Text on the top and status bars: `dim` (F1), or `fg` where a light bar
    /// (Mono Bright) leaves `dim` too faint to read.
    pub fn on_bar(&self) -> Color {
        if contrast(self.dim, self.bar) >= 4.5 { self.dim } else { self.fg }
    }

    /// Key names in hints: `accent`, or `bright` in Bright themes (F2).
    pub fn key(&self) -> Color {
        if self.bright_details { self.bright } else { self.accent }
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
                disks: rgb(0x56d4dd),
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
                PaneKind::Disks => c.disks,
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
        if focused && self.bright_details { BorderType::Thick } else { BorderType::Plain }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for kind in ThemeKind::all() {
            assert_eq!(ThemeKind::from_name(&kind.name()), Some(kind), "{}", kind.name());
            assert_eq!(kind.theme().kind, kind);
        }
        assert_eq!(ThemeKind::all().len(), 14);
        assert_eq!(ThemeKind::from_name("Ocean Bright"), Some(ThemeKind::Std { family: Family::Cobalt, bright: true }));
        assert_eq!(ThemeKind::from_name("nope"), None);
    }

    #[test]
    fn entropy_matches_the_guide() {
        let t = Theme::entropy();
        assert_eq!(
            (t.bg, t.border, t.accent, t.bright, t.bar),
            (rgb(0x0b0a0a), rgb(0x8a1420), rgb(0xd41f2f), rgb(0xff3d4f), rgb(0x3b0a10))
        );
        let b = Theme::family(Family::Entropy, true);
        assert_eq!(
            (b.bg, b.surface, b.border, b.accent, b.error),
            (rgb(0x080404), rgb(0x0e0002), rgb(0x5a141e), rgb(0xe11622), rgb(0xff4e4e))
        );
        assert!(b.bright_details && !t.bright_details);
    }

    #[test]
    fn bar_text_stays_readable() {
        for kind in ThemeKind::all() {
            let t = kind.theme();
            assert!(contrast(t.on_bar(), t.bar) >= 4.0, "{}", kind.name());
            assert!(contrast(t.on_accent, t.accent) >= 3.0, "{}", kind.name());
        }
    }

    #[test]
    fn light_accents_get_dark_text() {
        assert_eq!(Theme::family(Family::Entropy, false).on_accent, rgb(0xffffff));
        assert_eq!(Theme::family(Family::Cobalt, false).on_accent, rgb(0xffffff));
        assert_eq!(Theme::family(Family::Amber, false).on_accent, rgb(0x0b0a0a));
        assert_eq!(Theme::family(Family::Mono, true).on_accent, rgb(0x0b0a0a));
    }

    #[test]
    fn palette_file_maps_onto_roles() {
        let t = Theme::from_palette(
            "[meta]\nbright = true\n[bg]\nbase = \"#000102\"\n[red]\nprimary = \"#2f6fd4\"\nmid = \"#112233\"\n[junk]\nx = 1\n",
        );
        assert_eq!(t.bg, rgb(0x000102));
        assert_eq!(t.accent, rgb(0x2f6fd4));
        assert_eq!(t.ramp, [rgb(0x112233), rgb(0x2f6fd4), rgb(0xff4e4e)]);
        assert!(t.bright_details);
        // Missing keys fall back to Entropy Bright's values.
        assert_eq!(t.surface, rgb(0x0e0002));
        // A broken file is calm Entropy.
        assert_eq!(Theme::from_palette("not = [toml").accent, rgb(0xd41f2f));
    }
}
