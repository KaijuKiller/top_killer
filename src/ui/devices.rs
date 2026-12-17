//! Network and GPU panes, and the Network and GPU pages.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Row, Table};

use super::graph::BrailleGraph;
use super::monitor::{gib, graph, waiting};
use super::widgets::{meter, pane};
use crate::app::App;
use crate::collect::NetIf;
use crate::gpu::{GpuProcess, GpuSample, Vendor};
use crate::metrics::History;
use crate::theme::{PaneKind, Theme};

// ---------------------------------------------------------------- network

/// The busiest interface: graphs for down and up.
pub fn net_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let now = app.metrics.now.as_ref();
    let iface = now.and_then(|s| s.net.first());
    let detail = match now {
        Some(s) if s.net.is_empty() => Some("no interfaces".to_string()),
        _ => iface.map(|n| n.name.clone()),
    };
    let block = pane(t, PaneKind::Network, "NETWORK", detail, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(s) = now else {
        return waiting(frame, t, inner);
    };
    let Some(n) = iface else {
        let msg = if s.net.is_empty() { "no network interfaces" } else { "sampling…" };
        return centered(frame, t, inner, msg);
    };
    let Some(h) = app.metrics.net.get(&n.name) else {
        return waiting(frame, t, inner);
    };

    if inner.height < 4 {
        let lines = vec![
            rate_line(t, inner.width, "▼", "down", n.rx_rate, n.rx_total, None),
            rate_line(t, inner.width, "▲", "up", n.tx_rate, n.tx_total, None),
        ];
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let [down_l, down_g, up_l, up_g] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Fill(1)])
            .areas(inner);
    let rx_peak = rate_graph(frame, t, &h.rx, down_g);
    let tx_peak = rate_graph(frame, t, &h.tx, up_g);
    frame.render_widget(
        Paragraph::new(rate_line(t, inner.width, "▼", "down", n.rx_rate, n.rx_total, Some(rx_peak))),
        down_l,
    );
    frame.render_widget(
        Paragraph::new(rate_line(t, inner.width, "▲", "up", n.tx_rate, n.tx_total, Some(tx_peak))),
        up_l,
    );
}

/// Primary interface on top, every interface in a table below.
pub fn network_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let count = app.metrics.now.as_ref().map_or(0, |s| s.net.len()) as u16;
    let table_h = (count + 3).clamp(4, area.height / 2);
    let [top, bottom] = Layout::vertical([Constraint::Min(6), Constraint::Length(table_h)]).areas(area);
    net_pane(frame, app, top, focused);
    interface_table(frame, app, bottom);
}

fn interface_table(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let nets: &[NetIf] = app.metrics.now.as_ref().map_or(&[], |s| &s.net);
    let block = pane(t, PaneKind::Network, "INTERFACES", Some(nets.len().to_string()), false);
    let header = header(t, ["IFACE", "DOWN", "UP", "RX TOTAL", "TX TOTAL"], 1);
    let rows = nets.iter().map(|n| {
        let active = n.rx_rate + n.tx_rate > 0.0;
        Row::new([
            Line::from(n.name.clone()).fg(if active { t.fg } else { t.muted }),
            Line::from(rate(n.rx_rate)).right_aligned().fg(t.fg),
            Line::from(rate(n.tx_rate)).right_aligned().fg(t.fg),
            Line::from(bytes(n.rx_total)).right_aligned().fg(t.muted),
            Line::from(bytes(n.tx_total)).right_aligned().fg(t.muted),
        ])
    });
    let widths = [
        Constraint::Min(10),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(11),
        Constraint::Length(11),
    ];
    frame.render_widget(Table::new(rows, widths).header(header).column_spacing(2).block(block), area);
}

fn rate_line(
    t: &Theme,
    width: u16,
    arrow: &'static str,
    label: &'static str,
    now: f64,
    total: u64,
    peak: Option<f64>,
) -> Line<'static> {
    let mut spans = vec![
        Span::styled(format!("{arrow} "), Style::new().fg(t.accent).bold()),
        Span::styled(format!("{label:<5}"), Style::new().fg(t.dim)),
        Span::styled(format!("{:>11}", rate(now)), Style::new().fg(t.bright).bold()),
        Span::styled(format!(" · total {}", bytes(total)), Style::new().fg(t.muted)),
    ];
    if let Some(p) = peak {
        let scale = format!(" · scale {}", rate(p));
        // Only when it fits; a cut-off number reads as a wrong one.
        let used: usize = spans.iter().map(|s| s.width()).sum();
        if used + scale.chars().count() <= width as usize {
            spans.push(Span::styled(scale, Style::new().fg(t.muted)));
        }
    }
    Line::from(spans)
}

/// Draws a rate history scaled to its own peak in the visible window, and
/// returns that peak (at least 1 KiB/s, so an idle link stays flat).
fn rate_graph(frame: &mut Frame, t: &Theme, h: &History, area: Rect) -> f64 {
    let raw: Vec<f64> = h.last(area.width as usize * 2).collect();
    let peak = raw.iter().copied().fold(1024.0, f64::max);
    let scaled: Vec<f64> = raw.iter().map(|v| v * 100.0 / peak).collect();
    frame.render_widget(BrailleGraph { values: &scaled, ramp: t.ramp }, area);
    peak
}

// ---------------------------------------------------------------- gpu

/// One small pane per GPU, side by side, for the Overview.
pub fn gpu_row(frame: &mut Frame, app: &App, gpus: &[GpuSample], area: Rect) {
    let cols = Layout::horizontal(gpus.iter().map(|_| Constraint::Fill(1))).split(area);
    for (i, (g, cell)) in gpus.iter().zip(cols.iter()).enumerate() {
        gpu_compact(frame, app, i, g, *cell);
    }
}

fn gpu_title(i: usize) -> String {
    format!("GPU {i}")
}

fn gpu_compact(frame: &mut Frame, app: &App, i: usize, g: &GpuSample, area: Rect) {
    let t = &app.theme;
    let title = gpu_title(i);
    let block = pane(t, PaneKind::Gpu, &title, Some(g.name.clone()), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if let Some(msg) = unreadable(g) {
        return centered(frame, t, inner, &msg);
    }
    let bar_w = (inner.width / 4).clamp(4, 16);
    let mut first = labelled_meter(t, "util", bar_w, g.util);
    first.push(Span::raw("  "));
    first.extend(labelled_meter(t, "vram", bar_w, g.mem_pct()));
    let mut second = Vec::new();
    if let (Some(u), Some(tot)) = (g.mem_used, g.mem_total) {
        second.push(Span::styled(format!("{} / {}", gib(u), gib(tot)), Style::new().fg(t.fg)));
    }
    for part in [g.temp_c.map(temp), g.power_w.map(|w| format!("{w:.0} W")), g.fan_pct.map(|f| format!("fan {f:.0}%"))]
        .into_iter()
        .flatten()
    {
        if !second.is_empty() {
            second.push(Span::styled(" · ", Style::new().fg(t.mid)));
        }
        second.push(Span::styled(part, Style::new().fg(t.dim)));
    }
    let [l1, l2, g_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    frame.render_widget(Paragraph::new(Line::from(first)), l1);
    frame.render_widget(Paragraph::new(Line::from(second)), l2);
    if let Some(h) = app.metrics.gpu.get(&g.pci) {
        graph(frame, t, &h.util, g_area);
    }
}

/// Every GPU in full, with its processes below.
pub fn gpu_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let Some(s) = app.metrics.now.as_ref() else {
        let block = pane(t, PaneKind::Gpu, "GPU", None, focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        return waiting(frame, t, inner);
    };
    let gpus = &s.gpu.gpus;
    if gpus.is_empty() {
        let block = pane(t, PaneKind::Gpu, "GPU", Some("none".into()), focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        return centered(frame, t, inner, "no NVIDIA or AMD GPU found");
    }
    let procs_h = (s.gpu.procs.len() as u16 + 3).clamp(4, area.height / 3);
    let [cards, procs] = Layout::vertical([Constraint::Min(6), Constraint::Length(procs_h)]).areas(area);
    // A card with no numbers only needs room for its info column.
    let rows = Layout::vertical(gpus.iter().map(|g| match unreadable(g) {
        Some(_) => Constraint::Length(8),
        None => Constraint::Fill(1),
    }))
    .split(cards);
    for (i, (g, row)) in gpus.iter().zip(rows.iter()).enumerate() {
        gpu_full(frame, app, i, g, *row, focused && i == 0);
    }
    process_table(frame, t, gpus, &s.gpu.procs, procs);
}

fn gpu_full(frame: &mut Frame, app: &App, i: usize, g: &GpuSample, area: Rect, focused: bool) {
    let t = &app.theme;
    let title = gpu_title(i);
    let block = pane(t, PaneKind::Gpu, &title, Some(g.name.clone()), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if let Some(msg) = unreadable(g) {
        let [info, _, rest] =
            Layout::horizontal([Constraint::Length(30), Constraint::Length(1), Constraint::Min(0)]).areas(inner);
        frame.render_widget(Paragraph::new(info_lines(t, g)), info);
        return centered(frame, t, rest, &msg);
    }

    let info_w = if inner.width >= 70 { 30 } else { 0 };
    let [graphs, _, info] = Layout::horizontal([
        Constraint::Min(20),
        Constraint::Length(u16::from(info_w > 0)),
        Constraint::Length(info_w),
    ])
    .areas(inner);
    let bar_w = graphs.width.saturating_sub(30).clamp(4, 20);
    let [ul, ug, ml, mg] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Fill(1)])
            .areas(graphs);
    let mut util = labelled_meter(t, "util", bar_w, g.util);
    for (label, v) in [("enc", g.enc), ("dec", g.dec)] {
        if let Some(v) = v {
            util.push(Span::styled(format!("  {label} {v:.0}%"), Style::new().fg(t.muted)));
        }
    }
    let mut vram = labelled_meter(t, "vram", bar_w, g.mem_pct());
    if let (Some(u), Some(tot)) = (g.mem_used, g.mem_total) {
        vram.push(Span::styled(format!("  {} / {}", gib(u), gib(tot)), Style::new().fg(t.muted)));
    }
    frame.render_widget(Paragraph::new(Line::from(util)), ul);
    frame.render_widget(Paragraph::new(Line::from(vram)), ml);
    if let Some(h) = app.metrics.gpu.get(&g.pci) {
        graph(frame, t, &h.util, ug);
        graph(frame, t, &h.mem, mg);
    }
    if info_w > 0 {
        frame.render_widget(Paragraph::new(info_lines(t, g)), info);
    }
}

/// The right-hand column of facts about a GPU.
fn info_lines(t: &Theme, g: &GpuSample) -> Vec<Line<'static>> {
    let na = || "—".to_string();
    let clocks = match (g.core_mhz, g.mem_mhz) {
        (None, None) => na(),
        (c, m) => {
            format!("{} / {} MHz", c.map_or("—".into(), |c| c.to_string()), m.map_or("—".into(), |m| m.to_string()))
        }
    };
    let power = match (g.power_w, g.power_cap_w) {
        (Some(w), Some(c)) => format!("{w:.0} / {c:.0} W"),
        (Some(w), None) => format!("{w:.0} W"),
        _ => na(),
    };
    let driver = match g.vendor {
        Vendor::Nvidia => "nvidia (NVML)",
        Vendor::Amd => "amdgpu (sysfs)",
    };
    let rows: [(&str, String); 6] = [
        ("clocks", clocks),
        ("power", power),
        ("temp", g.temp_c.map_or_else(na, temp)),
        ("fan", g.fan_pct.map_or_else(na, |f| format!("{f:.0}%"))),
        ("pci", g.pci.clone()),
        ("driver", driver.to_string()),
    ];
    rows.into_iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(format!("{k:<8}"), Style::new().fg(t.accent)),
                Span::styled(v, Style::new().fg(if g.awake { t.fg } else { t.muted })),
            ])
        })
        .collect()
}

fn process_table(frame: &mut Frame, t: &Theme, gpus: &[GpuSample], procs: &[GpuProcess], area: Rect) {
    let block = pane(t, PaneKind::Processes, "GPU PROCESSES", Some(procs.len().to_string()), false);
    if procs.is_empty() {
        let inner = block.inner(area);
        frame.render_widget(block, area);
        return centered(frame, t, inner, "no processes using a GPU");
    }
    let header = header(t, ["PID", "NAME", "DEV", "TYPE", "GPU%", "VRAM"], 4);
    let rows = procs.iter().map(|p| {
        let dev = gpus.iter().position(|g| g.pci == p.pci).map_or("?".to_string(), |i| format!("gpu{i}"));
        Row::new([
            Line::from(p.pid.to_string()).right_aligned().fg(t.muted),
            Line::from(p.name.clone()).fg(t.fg),
            Line::from(dev).fg(t.dim),
            Line::from(p.kind).fg(t.dim),
            Line::from(p.util.map_or("—".into(), |u| format!("{u:.0}%"))).right_aligned().fg(t.bright),
            Line::from(p.mem.map_or("—".into(), mib)).right_aligned().fg(t.fg),
        ])
    });
    let widths = [
        Constraint::Length(7),
        Constraint::Min(12),
        Constraint::Length(5),
        Constraint::Length(8),
        Constraint::Length(5),
        Constraint::Length(9),
    ];
    frame.render_widget(Table::new(rows, widths).header(header).column_spacing(2).block(block), area);
}

/// A table header whose columns from `right_from` on (numbers) are right-aligned,
/// and the PID column too.
fn header<const N: usize>(t: &Theme, names: [&'static str; N], right_from: usize) -> Row<'static> {
    Row::new(names.into_iter().enumerate().map(|(i, n)| {
        let line = Line::from(n);
        if i >= right_from || n == "PID" { line.right_aligned() } else { line }
    }))
    .style(Style::new().fg(t.dim).bold())
}

/// Why a GPU has no numbers, if it has none.
fn unreadable(g: &GpuSample) -> Option<String> {
    if !g.awake { Some("sleeping — not polled".into()) } else { g.note.clone() }
}

fn labelled_meter(t: &Theme, label: &'static str, width: u16, pct: Option<f64>) -> Vec<Span<'static>> {
    let mut spans = vec![Span::styled(format!("{label} "), Style::new().fg(t.dim))];
    spans.extend(meter(t, width, pct.unwrap_or(0.0)));
    spans.push(Span::styled(pct.map_or("   —".into(), |p| format!(" {p:>3.0}%")), Style::new().fg(t.bright).bold()));
    spans
}

fn centered(frame: &mut Frame, t: &Theme, area: Rect, msg: &str) {
    let [mid] = Layout::vertical([Constraint::Length(1)]).flex(Flex::Center).areas(area);
    frame.render_widget(Paragraph::new(msg.to_string()).centered().fg(t.muted), mid);
}

fn temp(c: f64) -> String {
    format!("{c:.0}°C")
}

// ---------------------------------------------------------------- units

const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

/// `1536` → `1.5 KiB`.
pub fn bytes(n: u64) -> String {
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u < UNITS.len() - 1 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{n} B") } else { format!("{v:.1} {}", UNITS[u]) }
}

pub fn rate(per_sec: f64) -> String {
    format!("{}/s", bytes(per_sec.max(0.0) as u64))
}

fn mib(n: u64) -> String {
    format!("{} MiB", n / (1024 * 1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(1023), "1023 B");
        assert_eq!(bytes(1536), "1.5 KiB");
        assert_eq!(bytes(5 * 1024 * 1024 * 1024), "5.0 GiB");
        assert_eq!(rate(2.5 * 1024.0 * 1024.0), "2.5 MiB/s");
        assert_eq!(mib(300 * 1024 * 1024), "300 MiB");
    }
}
