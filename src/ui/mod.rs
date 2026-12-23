//! Drawing. Layout follows the Entropy_OS guide's IRC/Pane families:
//! a one-line top bar, the numbered menu on the left, panes on the right,
//! and a one-line status bar of `[bracketed]` fields.

mod devices;
mod disks;
mod graph;
mod monitor;
mod pages;
mod processes;
mod sensors;
mod widgets;

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::about::format_uptime;
use crate::app::{App, Focus};
use crate::page::Page;

const MENU_WIDTH: u16 = 22;
const MIN_WIDTH: u16 = 60;
const MIN_HEIGHT: u16 = 16;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let t = &app.theme;
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(t.bg).fg(t.fg)), area);

    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = format!("top_killer needs at least {MIN_WIDTH}×{MIN_HEIGHT} · now {}×{}", area.width, area.height);
        let [mid] = Layout::vertical([Constraint::Length(1)]).flex(Flex::Center).areas(area);
        frame.render_widget(Paragraph::new(msg).centered().fg(t.muted), mid);
        app.menu_hits.clear();
        return;
    }

    let [top, body, status] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0), Constraint::Length(1)]).areas(area);
    let [menu, content] = Layout::horizontal([Constraint::Length(MENU_WIDTH), Constraint::Min(0)]).areas(body);

    draw_top_bar(frame, app, top);
    draw_menu(frame, app, menu);
    pages::draw(frame, app, content);
    draw_status_bar(frame, app, status);
    if app.show_help {
        draw_help(frame, app, area);
    }
}

fn hint<'a>(t: &crate::theme::Theme, key: &'a str, label: &'a str) -> [Span<'a>; 2] {
    [Span::styled(key, Style::new().fg(t.key()).bold()), Span::styled(format!(" {label}"), Style::new().fg(t.on_bar()))]
}

fn draw_top_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let left = Line::from(vec![
        Span::styled(" top_killer ", Style::new().bg(t.accent).fg(t.on_accent).bold()),
        Span::styled(" │ ", Style::new().fg(t.on_bar())),
        Span::styled(format!("{} · {}", app.about.host, app.page.label().to_lowercase()), Style::new().fg(t.fg)),
    ]);
    let sep = || Span::styled(" · ", Style::new().fg(t.on_bar()));
    let mut right = Vec::new();
    for (i, (k, l)) in [("F1", "help"), ("Tab", "pane"), ("t", "theme"), ("q", "quit")].into_iter().enumerate() {
        if i > 0 {
            right.push(sep());
        }
        right.extend(hint(t, k, l));
    }
    right.push(Span::raw(" "));
    frame.render_widget(Block::new().style(Style::new().bg(t.bar)), area);
    frame.render_widget(Paragraph::new(left), area);
    frame.render_widget(Paragraph::new(Line::from(right).right_aligned()), area);
}

fn draw_menu(frame: &mut Frame, app: &mut App, area: Rect) {
    let t = app.theme.clone();
    let block = Block::new().borders(Borders::RIGHT).border_style(Style::new().fg(t.border));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    app.menu_hits.clear();
    let mut y = inner.y + 1;
    let bottom = inner.bottom().saturating_sub(1);
    let mut section = None;
    for page in Page::ALL {
        if section != Some(page.section()) {
            if section.is_some() {
                y += 1; // gap between sections
            }
            section = Some(page.section());
            if y >= bottom {
                break;
            }
            let title =
                Line::from(Span::styled(format!(" {}", page.section().title()), Style::new().fg(t.accent).bold()));
            frame.render_widget(Paragraph::new(title), Rect::new(inner.x, y, inner.width, 1));
            y += 1;
        }
        if y >= bottom {
            break;
        }
        let row = Rect::new(inner.x, y, inner.width, 1);
        let active = page == app.page;
        let (row_style, num_style) = match (active, app.focus) {
            (true, Focus::Menu) => (Style::new().bg(t.accent).fg(t.on_accent).bold(), Style::new().fg(t.on_accent)),
            (true, Focus::Content) => (Style::new().bg(t.select).fg(t.fg).bold(), Style::new().fg(t.fg)),
            (false, _) => (Style::new().fg(t.fg), Style::new().fg(t.muted)),
        };
        let line = Line::from(vec![Span::styled(format!(" {} ", page.number()), num_style), Span::raw(page.label())]);
        frame.render_widget(Paragraph::new(line).style(row_style), row);
        app.menu_hits.push((row, page));
        y += 1;
    }

    if inner.height > 2 {
        let hint_row = Rect::new(inner.x, inner.bottom() - 1, inner.width, 1);
        // The guide puts the sidebar hint in `mid` (A1).
        frame.render_widget(Paragraph::new(" 1-9 jump · Tab pane").fg(t.mid), hint_row);
    }
}

fn draw_status_bar(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let field = |text: String| -> [Span<'static>; 3] {
        [
            Span::styled("[", Style::new().fg(t.mid)),
            Span::styled(text, Style::new().fg(t.fg)),
            Span::styled("] ", Style::new().fg(t.mid)),
        ]
    };
    let focus = match app.focus {
        Focus::Menu => "menu",
        Focus::Content => "pane",
    };
    let mut spans = vec![Span::raw(" ")];
    spans.extend(field(format!("up {}", format_uptime(sysinfo::System::uptime().unwrap_or(0)))));
    spans.extend(field(format!("{}:{}", app.page.number(), app.page.label().to_lowercase())));
    spans.extend(field(format!("focus {focus}")));
    spans.extend(field(format!("{} ms", app.refresh.as_millis())));
    spans.extend(field(format!("theme {}", t.kind.name())));
    frame.render_widget(Paragraph::new(Line::from(spans)).style(Style::new().bg(t.bar)), area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let rows: &[(&str, &str)] = &[
        ("1 … 9", "jump to a page"),
        ("↑ ↓  j k", "move in the menu, or scroll"),
        ("PgUp PgDn", "scroll a page at a time"),
        ("Tab", "switch between menu and pane"),
        ("Enter  →", "go into the pane"),
        ("Esc  ←", "back to the menu"),
        ("t", "next theme"),
        ("/", "filter processes"),
        ("s r", "processes: sort, reverse"),
        ("c m g v p n u", "processes: sort by column"),
        ("x  Del", "processes: send a signal"),
        ("F1  ?", "this help"),
        ("q  Ctrl+Q", "quit"),
    ];
    let mut lines: Vec<Line> = rows
        .iter()
        .map(|(k, l)| {
            Line::from(vec![
                Span::styled(format!(" {k:<14}"), Style::new().fg(t.key()).bold()),
                Span::styled(*l, Style::new().fg(t.fg)),
            ])
        })
        .collect();
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(" Esc close", Style::new().fg(t.dim))));

    let w = 52.min(area.width);
    let h = (lines.len() as u16 + 2).min(area.height);
    let [popup] = Layout::horizontal([Constraint::Length(w)]).flex(Flex::Center).areas(area);
    let [popup] = Layout::vertical([Constraint::Length(h)]).flex(Flex::Center).areas(popup);
    let block = Block::bordered()
        .border_type(t.border_type(true))
        .border_style(Style::new().fg(t.accent))
        .title(Span::styled(" Help ", Style::new().fg(t.accent).bold()))
        .style(Style::new().bg(t.surface));
    frame.render_widget(Clear, popup);
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use crate::app::App;
    use crate::config::Config;
    use crate::page::Page;
    use crate::theme::ThemeKind;

    fn render(app: &mut App, w: u16, h: u16) -> String {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| super::draw(f, app)).unwrap();
        let buf = term.backend().buffer().clone();
        (0..h)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_page_and_theme_renders() {
        let mut app = App::new(&Config::default()).unwrap();
        for kind in ThemeKind::all() {
            app.set_theme(kind);
            for page in Page::ALL {
                app.page = page;
                let screen = render(&mut app, 120, 36);
                assert!(screen.contains("top_killer"));
                let title = match page {
                    Page::Overview => "CPU".to_string(),
                    Page::Disks => "DISK I/O".to_string(),
                    p => p.label().to_uppercase(),
                };
                assert!(screen.contains(&title), "{page:?} title missing");
            }
        }
        assert_eq!(app.menu_hits.len(), Page::ALL.len());
    }

    #[test]
    fn tiny_terminal_shows_a_message() {
        let mut app = App::new(&Config::default()).unwrap();
        assert!(render(&mut app, 40, 10).contains("needs at least"));
        assert!(app.menu_hits.is_empty());
    }

    /// Fills the histories with a made-up load so the graphs have something to draw.
    fn fake_samples(app: &mut App) {
        app.cpu_max_mhz = Some(5700);
        use crate::collect::NetIf;
        use crate::gpu::{GpuProcess, GpuReading, GpuSample, Vendor};
        for i in 0..300 {
            let x = i as f64;
            let cpu = 45.0 + 30.0 * (x / 9.0).sin() + 15.0 * (x / 3.1).sin();
            let wave = |p: f64, scale: f64| scale * (1.0 + (x / p).sin()).max(0.0);
            let net = vec![
                NetIf {
                    name: "enp5s0".into(),
                    rx_rate: wave(7.0, 6e6) + wave(2.3, 1e6),
                    tx_rate: wave(11.0, 4e5),
                    rx_total: 48 * 1024u64.pow(3),
                    tx_total: 3 * 1024u64.pow(3),
                },
                NetIf { name: "wlan0".into(), rx_total: 1024u64.pow(2) * 300, ..Default::default() },
            ];
            let mut dgpu = GpuSample::empty("0000:01:00.0".into(), "NVIDIA GeForce RTX 4080".into(), Vendor::Nvidia);
            dgpu.util = Some((55.0 + 40.0 * (x / 5.0).sin()).clamp(0.0, 100.0));
            dgpu.mem_used = Some(9 * 1024u64.pow(3));
            dgpu.mem_total = Some(16 * 1024u64.pow(3));
            dgpu.temp_c = Some(64.0);
            dgpu.power_w = Some(212.0);
            dgpu.power_cap_w = Some(320.0);
            dgpu.fan_pct = Some(48.0);
            dgpu.core_mhz = Some(2610);
            dgpu.mem_mhz = Some(11201);
            dgpu.enc = Some(12.0);
            dgpu.dec = Some(0.0);
            let mut igpu = GpuSample::empty("0000:0c:00.0".into(), "AMD Radeon 780M".into(), Vendor::Amd);
            igpu.awake = false;
            let r = |label: &str, kind, value, high, crit| crate::sensors::Reading {
                label: label.into(),
                kind,
                value,
                high,
                crit,
            };
            use crate::sensors::{Chip, Kind::*};
            let cpu_t = 58.0 + 14.0 * (x / 8.0).sin();
            let sensors = crate::sensors::SensorReading {
                chips: vec![
                    Chip {
                        name: "k10temp".into(),
                        readings: vec![
                            r("Tctl", Temp, cpu_t, Some(95.0), None),
                            r("Tccd1", Temp, cpu_t - 9.0, None, None),
                            r("Tccd2", Temp, cpu_t - 11.0, None, None),
                        ],
                    },
                    Chip { name: "nvme".into(), readings: vec![r("Composite", Temp, 38.9, Some(81.85), Some(84.85))] },
                    Chip {
                        name: "amdgpu".into(),
                        readings: vec![
                            r("edge", Temp, 64.0, Some(100.0), Some(105.0)),
                            r("junction", Temp, 88.0, Some(110.0), Some(115.0)),
                            r("fan1", Fan, 1480.0, None, None),
                            r("PPT", Power, 212.4, None, None),
                            r("vddgfx", Volt, 0.925, None, None),
                        ],
                    },
                    Chip {
                        name: "nct6798".into(),
                        readings: vec![
                            r("CPUTIN", Temp, 41.5, Some(80.0), None),
                            r("SYSTIN", Temp, 33.0, None, None),
                            r("fan1", Fan, 0.0, None, None),
                            r("fan2", Fan, 1135.0, None, None),
                            r("in0", Volt, 1.032, None, None),
                        ],
                    },
                ],
                cpu_temp: Some(cpu_t),
                cpu_power_w: Some(45.0 + 30.0 * (x / 8.0).sin()),
                power_note: None,
            };
            let gpu = GpuReading {
                gpus: vec![dgpu, igpu],
                procs: vec![
                    GpuProcess {
                        pid: 4121,
                        name: "blender".into(),
                        pci: "0000:01:00.0".into(),
                        kind: "compute",
                        util: Some(71.0),
                        mem: Some(6 * 1024u64.pow(3)),
                    },
                    GpuProcess {
                        pid: 1877,
                        name: "kwin_wayland".into(),
                        pci: "0000:01:00.0".into(),
                        kind: "graphics",
                        util: Some(3.0),
                        mem: Some(400 * 1024u64.pow(2)),
                    },
                ],
            };
            app.metrics.update(crate::collect::Snapshot {
                cpu_total: cpu.clamp(0.0, 100.0),
                cores: (0..16).map(|c| ((c * 37 + i) % 100) as f64).collect(),
                freq_mhz: (4500.0 + 300.0 * (x / 6.0).sin() + 150.0 * (x / 2.2).cos()) as u64,
                load: [2.31, 1.98, 1.75],
                mem_used: (18.4 * 1024f64.powi(3) + x * 1e7) as u64,
                mem_total: 32 * 1024u64.pow(3),
                swap_used: 200 * 1024u64.pow(2),
                swap_total: 8 * 1024u64.pow(3),
                net,
                gpu,
                sensors,
                procs: fake_procs(i),
                disks: fake_disks(x),
            });
        }
    }

    /// `cargo test print_overview -- --ignored --nocapture` prints the Overview page.
    #[test]
    #[ignore]
    fn print_overview() {
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        println!("{}", render(&mut app, 120, 34));
    }

    fn fake_disks(x: f64) -> Vec<crate::collect::DiskInfo> {
        let gib = 1024u64.pow(3);
        let d = |device: &str, mount: &str, fs: &str, kind, total: u64, avail: u64, r: f64, w: f64| {
            crate::collect::DiskInfo {
                device: device.into(),
                mount: mount.into(),
                fs: fs.into(),
                kind,
                removable: mount.starts_with("/run/media"),
                total,
                avail,
                read_rate: r,
                write_rate: w,
                read_total: 812 * gib,
                write_total: 1430 * gib,
            }
        };
        let r = 40e6 * (1.0 + (x / 6.0).sin()).max(0.0);
        let w = 12e6 * (1.0 + (x / 4.0).cos()).max(0.0);
        vec![
            d("/dev/nvme0n1p2", "/", "btrfs", "ssd", 930 * gib, 412 * gib, r, w),
            d("/dev/nvme0n1p1", "/boot", "vfat", "ssd", gib, gib * 7 / 10, 0.0, 0.0),
            d("/dev/nvme0n1p2", "/home", "btrfs", "ssd", 930 * gib, 412 * gib, r, w),
            d("/dev/sda1", "/run/media/entropy/backup", "ext4", "hdd", 3726 * gib, 380 * gib, 0.0, 2e5),
        ]
    }

    fn fake_procs(i: usize) -> Vec<crate::procs::ProcInfo> {
        let gib = 1024u64.pow(3);
        let mib = 1024u64.pow(2);
        let mk = |pid, user: &str, name: &str, cmd: &str, state, threads, cpu: f64, mem: u64| crate::procs::ProcInfo {
            pid,
            user: user.into(),
            name: name.into(),
            cmd: cmd.into(),
            state,
            threads,
            cpu,
            mem,
            gpu: None,
            vram: None,
        };
        let x = i as f64;
        let mut v = vec![
            mk(1, "root", "systemd", "/sbin/init splash", 'S', 1, 0.0, 14 * mib),
            mk(2, "root", "kthreadd", "", 'S', 1, 0.0, 0),
            mk(812, "root", "Xwayland", "/usr/bin/Xwayland :0 -rootless", 'S', 9, 2.1, 120 * mib),
            mk(1877, "entropy", "kwin_wayland", "/usr/bin/kwin_wayland --xwayland", 'S', 24, 4.3, 310 * mib),
            mk(
                2203,
                "entropy",
                "firefox",
                "/usr/lib/firefox/firefox",
                'S',
                112,
                18.0 + 6.0 * (x / 3.0).sin(),
                2 * gib + 700 * mib,
            ),
            mk(3310, "entropy", "fish", "/usr/bin/fish", 'S', 1, 0.0, 9 * mib),
            mk(4121, "entropy", "blender", "/opt/blender/blender scene.blend", 'R', 38, 182.5, 7 * gib),
            mk(4410, "entropy", "cargo", "cargo build --release", 'R', 17, 96.0, 900 * mib),
            mk(4433, "entropy", "rustc", "rustc --crate-name top_killer src/main.rs", 'R', 6, 99.8, 1200 * mib),
            mk(5120, "entropy", "top_killer", "./target/release/top_killer", 'S', 3, 1.2, 22 * mib),
            mk(6001, "root", "kworker/3:1", "", 'I', 1, 0.0, 0),
            mk(6620, "entropy", "defunct_job", "", 'Z', 1, 0.0, 0),
        ];
        v[6].gpu = Some(71.0);
        v[6].vram = Some(6 * gib);
        v[3].gpu = Some(3.0);
        v[3].vram = Some(400 * mib);
        v
    }

    #[test]
    fn process_keys_sort_filter_select_and_confirm() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        let press = |app: &mut App, c| app.on_key(KeyEvent::from(c));

        // `/` from anywhere goes to the page and takes typed text, even `q`.
        press(&mut app, KeyCode::Char('/'));
        assert_eq!(app.page, Page::Processes);
        for c in "rq".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(app.running());
        assert_eq!(app.procs.filter, "rq");
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Char('u'));
        press(&mut app, KeyCode::Enter);
        assert!(!app.procs.filtering);
        let screen = render(&mut app, 140, 30);
        assert!(screen.contains("rustc") && !screen.contains("firefox"), "filter 'ru' keeps rustc only");

        // Esc in the pane clears the filter first, then goes to the menu.
        press(&mut app, KeyCode::Esc);
        assert!(app.procs.filter.is_empty());
        assert_eq!(app.focus, crate::app::Focus::Content);

        // Sorted by CPU, the busiest is selected; down moves to the next.
        render(&mut app, 140, 30);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.procs.selected, Some(4433), "blender, then rustc");
        press(&mut app, KeyCode::Char('m'));
        assert_eq!(app.procs.sort, crate::procs::SortKey::Mem);
        assert_eq!(app.procs.selected, Some(4433), "the selection follows the process");

        // x asks first; n cancels without sending anything.
        press(&mut app, KeyCode::Char('x'));
        assert_eq!(app.procs.confirm.as_ref().map(|c| c.0), Some(4433));
        assert!(render(&mut app, 140, 30).contains("Send SIGTERM to 4433 (rustc)?"));
        press(&mut app, KeyCode::Char('q'));
        assert!(app.procs.confirm.is_none());
        assert!(app.running(), "q in the dialog cancels, it doesn't quit");
    }

    #[test]
    fn sensor_list_scrolls_within_bounds() {
        use ratatui::crossterm::event::{KeyCode, KeyEvent};
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        app.page = Page::Sensors;
        app.focus = crate::app::Focus::Content;
        render(&mut app, 120, 20);
        let max = app.scroll_max.get();
        assert!(max > 0, "20 rows can't hold every sensor");
        for _ in 0..100 {
            app.on_key(KeyEvent::from(KeyCode::Down));
        }
        assert_eq!(app.scroll, max);
        let bottom = render(&mut app, 120, 20);
        assert!(bottom.contains("in0"), "the last sensor is visible at the bottom");
        app.on_key(KeyEvent::from(KeyCode::Char('1')));
        assert_eq!(app.scroll, 0, "a new page starts at the top");
    }

    /// `cargo test print_devices -- --ignored --nocapture` prints the Network, GPU and Sensors pages.
    #[test]
    #[ignore]
    fn print_devices() {
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        for page in [Page::Network, Page::Gpu, Page::Sensors, Page::Processes, Page::Disks] {
            app.page = page;
            println!("{}", render(&mut app, 120, 34));
        }
    }

    /// `cargo test print_about -- --ignored --nocapture` prints the About page.
    #[test]
    #[ignore]
    fn print_about() {
        let mut app = App::new(&Config::default()).unwrap();
        app.page = Page::About;
        if let Ok(id) = std::env::var("TK_OS_ID") {
            app.about.os_id = id;
        }
        println!("{}", render(&mut app, 120, 34));
    }

    /// The screen as HTML: one fixed-size box per terminal cell, so the
    /// grid stays exact whatever font draws the braille and box characters.
    fn to_html(app: &mut App, w: u16, h: u16) -> String {
        use ratatui::style::{Color, Modifier};
        let hex = |c: Color, default: &str| match c {
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
            _ => default.to_string(),
        };
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| super::draw(f, app)).unwrap();
        let buf = term.backend().buffer().clone();
        let bg0 = hex(app.theme.bg, "#000");
        let fg0 = hex(app.theme.fg, "#ccc");
        let mut html = format!(
            "<!doctype html><html><head><meta charset=utf-8><style>\
             body{{margin:0;background:{bg0}}}\
             #t{{display:grid;grid-template-columns:repeat({w},9px);grid-auto-rows:19px;padding:10px;width:max-content;\
             font:15px/19px 'JetBrains Mono','DejaVu Sans Mono','DejaVu Sans',monospace}}\
             #t span{{display:block;overflow:hidden;white-space:pre;text-align:center}}\
             </style></head><body><div id=t>"
        );
        for y in 0..h {
            for x in 0..w {
                let c = &buf[(x, y)];
                let mut style = format!("color:{};background:{}", hex(c.fg, &fg0), hex(c.bg, &bg0));
                if c.modifier.contains(Modifier::BOLD) {
                    style += ";font-weight:bold";
                }
                // Braille and block glyphs come from DejaVu Sans; scale them to the cell.
                let sym = c.symbol();
                if sym.chars().next().is_some_and(|ch| ('\u{2800}'..='\u{28ff}').contains(&ch)) {
                    style += ";font-family:'DejaVu Sans';font-size:17px";
                }
                let sym = match sym {
                    "<" => "&lt;",
                    ">" => "&gt;",
                    "&" => "&amp;",
                    s => s,
                };
                html += &format!("<span style=\"{style}\">{sym}</span>");
            }
        }
        html += "</div></body></html>";
        html
    }

    /// `TK_OUT=dir cargo test html_preview -- --ignored` writes each theme's
    /// Overview and Processes pages as coloured HTML, for checking colours.
    #[test]
    #[ignore]
    fn html_preview() {
        let out = std::path::PathBuf::from(std::env::var("TK_OUT").unwrap_or_else(|_| "target/preview".into()));
        std::fs::create_dir_all(&out).unwrap();
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        app.procs.selected = Some(4121);
        for kind in ThemeKind::all() {
            app.set_theme(kind);
            for (page, focus) in
                [(Page::Overview, crate::app::Focus::Menu), (Page::Processes, crate::app::Focus::Content)]
            {
                app.page = page;
                app.focus = focus;
                let name = format!("{}-{}.html", kind.name().replace(' ', "_"), page.label().to_lowercase());
                std::fs::write(out.join(name), to_html(&mut app, 120, 34)).unwrap();
            }
        }
    }

    /// `TK_OUT=dir cargo test readme_shots -- --ignored` writes the pages
    /// shown in the README, on a made-up machine, for `docs/screenshots.sh`.
    #[test]
    #[ignore]
    fn readme_shots() {
        use crate::app::Focus;
        let out = std::path::PathBuf::from(std::env::var("TK_OUT").unwrap_or_else(|_| "target/readme".into()));
        std::fs::create_dir_all(&out).unwrap();
        let mut app = App::new(&Config::default()).unwrap();
        fake_samples(&mut app);
        app.cpu_brand = "Ryzen 9 7950X".into();
        app.about.user = "kaiju".into();
        app.about.host = "workstation".into();
        app.about.os_id = "entropy".into();
        app.about.fields = vec![
            ("OS", "Entropy_OS x86_64".into()),
            ("Kernel", "6.18.2".into()),
            ("Uptime", "3 days, 4 hours".into()),
            ("Packages", "1342 (nix-system)".into()),
            ("Shell", "fish".into()),
            ("WM / DE", "Pinnacle".into()),
            ("Terminal", "ghostty".into()),
            ("CPU", "AMD Ryzen 9 7950X (32) @ 5.7 GHz".into()),
            ("GPU", "NVIDIA GeForce RTX 4080".into()),
            ("GPU", "AMD Radeon 780M".into()),
            ("Memory", "18.4 GiB / 32.0 GiB".into()),
        ];
        app.procs.selected = Some(4121);
        let shots: &[(&str, Page, Focus, ThemeKind, u16, u16)] = &[
            ("overview", Page::Overview, Focus::Menu, ThemeKind::System, 132, 34),
            ("cpu", Page::Cpu, Focus::Menu, ThemeKind::System, 132, 34),
            ("gpu", Page::Gpu, Focus::Content, ThemeKind::System, 132, 34),
            ("sensors", Page::Sensors, Focus::Menu, ThemeKind::System, 132, 34),
            ("processes", Page::Processes, Focus::Content, ThemeKind::System, 132, 34),
            ("disks", Page::Disks, Focus::Menu, ThemeKind::System, 132, 34),
            ("network", Page::Network, Focus::Menu, ThemeKind::System, 132, 34),
            ("about", Page::About, Focus::Menu, ThemeKind::System, 132, 34),
        ];
        for (name, page, focus, kind, w, h) in shots {
            app.set_theme(*kind);
            app.page = *page;
            app.focus = *focus;
            std::fs::write(out.join(format!("{name}.html")), to_html(&mut app, *w, *h)).unwrap();
        }
        // One Overview per theme for the gallery.
        app.page = Page::Overview;
        app.focus = Focus::Menu;
        for kind in ThemeKind::all() {
            if kind == ThemeKind::System {
                continue;
            }
            app.set_theme(kind);
            let name = format!("theme-{}.html", kind.name().replace(' ', "-"));
            std::fs::write(out.join(name), to_html(&mut app, 120, 34)).unwrap();
        }
    }
}
