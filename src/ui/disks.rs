//! Disks: read/write graphs, space per mount, and a compact pane for the Overview.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Row, Table};

use super::devices::{bytes, centered, rate, rate_line};
use super::monitor::{scaled_graph, waiting};
use super::widgets::{meter, pane};
use crate::app::App;
use crate::collect::{DiskInfo, disk_io};
use crate::theme::{PaneKind, Theme};

pub fn disks_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let count = app.metrics.now.as_ref().map_or(0, |s| s.disks.len()) as u16;
    let table_h = (count + 3).clamp(4, area.height * 2 / 3);
    let [top, bottom] = Layout::vertical([Constraint::Min(6), Constraint::Length(table_h)]).areas(area);
    io_pane(frame, app, top, focused);
    mount_table(frame, app, bottom);
}

/// Read and write graphs for all disks together.
fn io_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let now = app.metrics.now.as_ref();
    let io = now.map(|s| disk_io(&s.disks));
    let detail = io.map(|io| format!("{} device{}", io.devices, if io.devices == 1 { "" } else { "s" }));
    let block = pane(t, PaneKind::Disks, "DISK I/O", detail, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(io) = io else { return waiting(frame, t, inner) };
    if io.devices == 0 {
        return centered(frame, t, inner, "no disks found");
    }
    let m = &app.metrics;
    let [rl, rg, wl, wg] =
        Layout::vertical([Constraint::Length(1), Constraint::Fill(1), Constraint::Length(1), Constraint::Fill(1)])
            .areas(inner);
    // At least 64 KiB/s full-scale, so an idle disk stays flat.
    let rp = scaled_graph(frame, t, &m.disk_read, rg, 65536.0);
    let wp = scaled_graph(frame, t, &m.disk_write, wg, 65536.0);
    let w = inner.width;
    frame.render_widget(Paragraph::new(rate_line(t, w, "▼", "read", io.read_rate, io.read_total, Some(rp))), rl);
    frame.render_widget(Paragraph::new(rate_line(t, w, "▲", "write", io.write_rate, io.write_total, Some(wp))), wl);
}

fn mount_table(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let disks: &[DiskInfo] = app.metrics.now.as_ref().map_or(&[], |s| &s.disks);
    let block = pane(t, PaneKind::Disks, "MOUNTS", Some(disks.len().to_string()), false);
    if disks.is_empty() {
        let inner = block.inner(area);
        frame.render_widget(block, area);
        return centered(frame, t, inner, "no mounted filesystems");
    }
    let wide = area.width >= 100;
    let meter_w: u16 = if wide { 12 } else { 6 };
    let mut heads = vec![("MOUNT", false), ("DEVICE", false)];
    if wide {
        heads.push(("FS", false));
    }
    heads.extend([("USED", false), ("", true), ("SIZE", true), ("FREE", true), ("READ", true), ("WRITE", true)]);
    let header = Row::new(heads.iter().map(|(h, right)| {
        let l = Line::from(*h).fg(t.dim).bold();
        if *right { l.right_aligned() } else { l }
    }));
    let rows = disks.iter().map(|d| {
        let pct = d.used_pct();
        let mut used = meter(t, meter_w, pct).to_vec();
        used.push(Span::styled(format!(" {pct:>3.0}%"), Style::new().fg(t.meter_color(pct))));
        let mut device = d.device.trim_start_matches("/dev/").to_string();
        let tags: Vec<&str> =
            [d.kind, if d.removable { "removable" } else { "" }].into_iter().filter(|s| !s.is_empty()).collect();
        if wide && !tags.is_empty() {
            device += &format!(" · {}", tags.join(" "));
        }
        let mut cells = vec![Line::from(d.mount.clone()).fg(t.fg), Line::from(device).fg(t.muted)];
        if wide {
            cells.push(Line::from(d.fs.clone()).fg(t.dim));
        }
        cells.extend([
            Line::from(used),
            Line::from(bytes(d.used())).right_aligned().fg(t.fg),
            Line::from(bytes(d.total)).right_aligned().fg(t.dim),
            Line::from(bytes(d.avail)).right_aligned().fg(t.muted),
            Line::from(rate(d.read_rate)).right_aligned().fg(t.fg),
            Line::from(rate(d.write_rate)).right_aligned().fg(t.fg),
        ]);
        Row::new(cells)
    });
    let mut widths = vec![Constraint::Fill(3), Constraint::Fill(2)];
    if wide {
        widths.push(Constraint::Length(6));
    }
    widths.extend([
        Constraint::Length(meter_w + 5),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(10),
        Constraint::Length(11),
        Constraint::Length(11),
    ]);
    frame.render_widget(Table::new(rows, widths).header(header).column_spacing(1).block(block), area);
}

/// The Overview's disk pane: total I/O, then space per mount.
pub fn disks_compact(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let now = app.metrics.now.as_ref();
    let block = pane(t, PaneKind::Disks, "DISKS", now.map(|s| s.disks.len().to_string()), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(s) = now else { return waiting(frame, t, inner) };
    if s.disks.is_empty() {
        return centered(frame, t, inner, "no disks found");
    }
    let io = disk_io(&s.disks);
    let mut lines = vec![Line::from(vec![
        Span::styled("▼ ", Style::new().fg(t.accent).bold()),
        Span::styled(rate(io.read_rate), Style::new().fg(t.bright)),
        Span::styled("  ▲ ", Style::new().fg(t.accent).bold()),
        Span::styled(rate(io.write_rate), Style::new().fg(t.bright)),
    ])];
    lines.extend(s.disks.iter().map(|d| mount_line(t, d, inner.width)));
    frame.render_widget(Paragraph::new(lines), inner);
}

/// `/home  ████████  61%  1.1 TiB` fitted to `width`.
fn mount_line(t: &Theme, d: &DiskInfo, width: u16) -> Line<'static> {
    // Sizes are padded so the meters line up.
    const SIZE_W: usize = 9;
    let pct = d.used_pct();
    let size = bytes(d.total);
    let fixed = 1 + 5 + 1 + SIZE_W; // gap, " 56%", gap, size
    let name_w = (width as usize).saturating_sub(fixed + 6).clamp(4, 16);
    let bar_w = (width as usize).saturating_sub(name_w + fixed).min(20) as u16;
    let mut name: String = d.mount.chars().take(name_w).collect();
    if d.mount.chars().count() > name_w {
        name.pop();
        name.push('…');
    }
    let mut spans = vec![Span::styled(format!("{name:<name_w$} "), Style::new().fg(t.dim))];
    spans.extend(meter(t, bar_w, pct));
    spans.push(Span::styled(format!(" {pct:>3.0}%"), Style::new().fg(t.fg)));
    spans.push(Span::styled(format!(" {size:>SIZE_W$}"), Style::new().fg(t.muted)));
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mount_lines_fit_their_width() {
        let t = Theme::entropy();
        let d = DiskInfo {
            mount: "/run/media/entropy/a-very-long-label".into(),
            total: 2 * 1024u64.pow(4),
            avail: 1024u64.pow(4),
            ..Default::default()
        };
        for w in [24u16, 40, 60] {
            let line = mount_line(&t, &d, w);
            assert!(line.width() <= w as usize, "{} > {w}", line.width());
            assert!(line.to_string().contains("50%"));
        }
        assert!(mount_line(&t, &d, 40).to_string().contains('…'));
    }
}
