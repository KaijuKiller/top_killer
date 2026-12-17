//! The CPU and memory panes, and the Overview that puts every pane together.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::graph::BrailleGraph;
use super::widgets::{meter, pane};
use crate::app::App;
use crate::metrics::History;
use crate::theme::{PaneKind, Theme};

/// Width of one per-core entry: `c12 ████████ 100%` plus a gap.
const CORE_W: u16 = 21;

pub fn overview(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let gpus = app.metrics.now.as_ref().map_or(&[][..], |s| &s.gpu.gpus[..]);
    // GPUs get a row only when there are any, and only when there's room for it.
    let gpu_h = if gpus.is_empty() || area.height < 24 { 0 } else { (area.height / 4).max(6) };
    let [cpu, middle, gpu] =
        Layout::vertical([Constraint::Percentage(45), Constraint::Min(6), Constraint::Length(gpu_h)]).areas(area);
    let [left, net] = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(middle);
    // Memory over disks, as btop does, when there's height for both.
    let disk_rows = app.metrics.now.as_ref().map_or(0, |s| s.disks.len() as u16);
    // Memory needs 5 rows (ram, swap, a graph line); disks get the rest, up to one row per mount.
    let disk_h = if left.height >= 10 && disk_rows > 0 { (disk_rows + 3).min(left.height - 5) } else { 0 };
    let [mem, disks] = Layout::vertical([Constraint::Min(5), Constraint::Length(disk_h)]).areas(left);
    cpu_pane(frame, app, cpu, focused);
    memory_pane(frame, app, mem, false);
    if disk_h > 0 {
        super::disks::disks_compact(frame, app, disks);
    }
    super::devices::net_pane(frame, app, net, false);
    if gpu_h > 0 {
        super::devices::gpu_row(frame, app, gpus, gpu);
    }
}

pub fn cpu_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    cpu_pane(frame, app, area, focused);
}

pub fn memory_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    memory_pane(frame, app, area, focused);
}

pub(super) fn graph(frame: &mut Frame, t: &Theme, history: &History, area: Rect) {
    let values: Vec<f64> = history.last(area.width as usize * 2).collect();
    frame.render_widget(BrailleGraph { values: &values, ramp: t.ramp }, area);
}

/// Draws a history that has no fixed top (rates, clocks, watts) scaled to its
/// own peak in the visible window, and returns that peak (at least `floor`).
pub(super) fn scaled_graph(frame: &mut Frame, t: &Theme, h: &History, area: Rect, floor: f64) -> f64 {
    let raw: Vec<f64> = h.last(area.width as usize * 2).collect();
    let peak = raw.iter().copied().fold(floor, f64::max);
    let scaled: Vec<f64> = raw.iter().map(|v| v * 100.0 / peak).collect();
    frame.render_widget(BrailleGraph { values: &scaled, ramp: t.ramp }, area);
    peak
}

pub(super) fn waiting(frame: &mut Frame, t: &Theme, area: Rect) {
    let [mid] = Layout::vertical([Constraint::Length(1)]).flex(Flex::Center).areas(area);
    frame.render_widget(Paragraph::new("sampling…").centered().fg(t.muted), mid);
}

fn cpu_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let now = app.metrics.now.as_ref();
    let mut detail = app.cpu_brand.clone();
    if let Some(s) = now {
        if s.freq_mhz > 0 {
            detail += &format!(" · {:.2} GHz", s.freq_mhz as f64 / 1000.0);
        }
        if let Some(c) = s.sensors.cpu_temp {
            detail += &format!(" · {c:.0}°C");
        }
    }
    let block = pane(t, PaneKind::Cpu, "CPU", Some(detail), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(s) = now else {
        return waiting(frame, t, inner);
    };

    // Per-core meters in as many columns as the height needs, if they fit.
    let rows = inner.height.max(1) as usize;
    let cols = s.cores.len().div_ceil(rows).max(1) as u16;
    let cores_w = (cols * CORE_W).min(inner.width.saturating_sub(24));
    let [left, _, right] =
        Layout::horizontal([Constraint::Min(20), Constraint::Length(1), Constraint::Length(cores_w)]).areas(inner);

    let [graph_area, total_area] = Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(left);
    graph(frame, t, &app.metrics.cpu, graph_area);
    let mut total = vec![Span::styled("total ", Style::new().fg(t.dim))];
    total.extend(meter(t, 16, s.cpu_total));
    total.push(Span::styled(format!(" {:>3.0}%", s.cpu_total), Style::new().fg(t.bright).bold()));
    total.push(Span::styled(
        format!(" · load {:.2} {:.2} {:.2}", s.load[0], s.load[1], s.load[2]),
        Style::new().fg(t.muted),
    ));
    frame.render_widget(Paragraph::new(Line::from(total)), total_area);

    let fit_cols = (right.width / CORE_W).max(1) as usize;
    for (i, pct) in s.cores.iter().enumerate() {
        let (col, row) = (i / rows, i % rows);
        if col >= fit_cols {
            break;
        }
        let cell = Rect::new(right.x + col as u16 * CORE_W, right.y + row as u16, CORE_W, 1).intersection(right);
        let mut spans = vec![Span::styled(format!("{:<4}", format!("c{i}")), Style::new().fg(t.muted))];
        spans.extend(meter(t, 8, *pct));
        spans.push(Span::styled(format!(" {pct:>3.0}%"), Style::new().fg(t.fg)));
        frame.render_widget(Paragraph::new(Line::from(spans)), cell);
    }
}

fn memory_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let now = app.metrics.now.as_ref();
    let detail = now.map(|s| gib(s.mem_total));
    let block = pane(t, PaneKind::Memory, "MEMORY", detail, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(s) = now else {
        return waiting(frame, t, inner);
    };

    let bar_w = inner.width.saturating_sub(30).clamp(6, 40);
    let row = |label: &'static str, used: u64, total: u64, pct: f64| {
        let mut spans = vec![Span::styled(format!("{label:<5}"), Style::new().fg(t.dim))];
        spans.extend(meter(t, bar_w, pct));
        spans.push(Span::styled(format!(" {} / {}", gib(used), gib(total)), Style::new().fg(t.fg)));
        spans.push(Span::styled(format!("  {pct:.0}%"), Style::new().fg(t.muted)));
        Line::from(spans)
    };
    let lines =
        vec![row("ram", s.mem_used, s.mem_total, s.mem_pct()), row("swap", s.swap_used, s.swap_total, s.swap_pct())];
    let [text, _, graph_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    frame.render_widget(Paragraph::new(lines), text);
    graph(frame, t, &app.metrics.mem, graph_area);
}

pub(super) fn gib(bytes: u64) -> String {
    format!("{:.1}G", bytes as f64 / 1024f64.powi(3))
}
