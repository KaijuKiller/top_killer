//! The Sensors page, after s-tui: temperature, frequency, utilisation and
//! power graphs on the left, every hwmon sensor grouped by chip on the right.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::devices::centered;
use super::monitor::{graph, scaled_graph, waiting};
use super::widgets::{meter, pane};
use crate::app::App;
use crate::metrics::History;
use crate::sensors::{Chip, Kind, Reading};
use crate::theme::{PaneKind, Theme};

/// Width of the sensor list when it sits beside the graphs.
const LIST_W: u16 = 44;

pub fn sensors_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let (graphs, list) = if area.width >= 90 {
        let [g, l] = Layout::horizontal([Constraint::Min(40), Constraint::Length(LIST_W)]).areas(area);
        (g, l)
    } else {
        let [g, l] = Layout::vertical([Constraint::Percentage(50), Constraint::Fill(1)]).areas(area);
        (g, l)
    };
    graph_panes(frame, app, graphs);
    sensor_list(frame, app, list, focused);
}

fn graph_panes(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let m = &app.metrics;
    let now = m.now.as_ref();
    let rows = Layout::vertical([Constraint::Fill(1); 4]).split(area);

    // Temperature, on a fixed 0–100 °C scale.
    let temp = now.and_then(|s| s.sensors.cpu_temp);
    let detail = temp.map(|c| format!("cpu {c:.0}°C · peak {:.0}°C", peak(&m.cpu_temp, rows[0].width).max(c)));
    let inner = framed(frame, t, PaneKind::Sensors, "TEMPERATURE", detail, rows[0]);
    match (now, temp) {
        (None, _) => waiting(frame, t, inner),
        (Some(_), None) => centered(frame, t, inner, "no CPU temperature sensor"),
        (Some(_), Some(_)) => graph(frame, t, &m.cpu_temp, inner),
    }

    let ghz = |mhz: u64| mhz as f64 / 1000.0;
    let detail = now.filter(|s| s.freq_mhz > 0).map(|s| match app.cpu_max_mhz {
        Some(max) => format!("{:.2} / {:.2} GHz", ghz(s.freq_mhz), ghz(max)),
        None => format!("{:.2} GHz", ghz(s.freq_mhz)),
    });
    let inner = framed(frame, t, PaneKind::Cpu, "FREQUENCY", detail, rows[1]);
    match now {
        None => waiting(frame, t, inner),
        Some(s) if s.freq_mhz == 0 => centered(frame, t, inner, "CPU clock not reported"),
        Some(_) => {
            // Scaled to the max clock, so a steady clock isn't drawn as full.
            let top = app.cpu_max_mhz.map_or(1000.0, |m| m as f64);
            scaled_graph(frame, t, &m.freq, inner, top);
        }
    }

    let detail = now.map(|s| format!("{:.0}%", s.cpu_total));
    let inner = framed(frame, t, PaneKind::Cpu, "UTILIZATION", detail, rows[2]);
    match now {
        None => waiting(frame, t, inner),
        Some(_) => graph(frame, t, &m.cpu, inner),
    }

    let power = now.and_then(|s| s.sensors.cpu_power_w);
    let detail = power.map(|w| format!("package {w:.1} W · peak {:.0} W", peak(&m.cpu_power, rows[3].width).max(w)));
    let inner = framed(frame, t, PaneKind::Power, "POWER", detail, rows[3]);
    match (now, power) {
        (None, _) => waiting(frame, t, inner),
        (Some(s), None) => {
            // The first RAPL read has nothing to compare with yet.
            let msg = s.sensors.power_note.unwrap_or("sampling…");
            centered(frame, t, inner, msg)
        }
        (Some(_), Some(_)) => {
            scaled_graph(frame, t, &m.cpu_power, inner, 5.0);
        }
    }
}

/// Every chip and its readings, scrollable.
fn sensor_list(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let chips: &[Chip] = app.metrics.now.as_ref().map_or(&[], |s| &s.sensors.chips);
    let count: usize = chips.iter().map(|c| c.readings.len()).sum();
    let block = pane(t, PaneKind::Sensors, "SENSORS", Some(count.to_string()), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if app.metrics.now.is_none() {
        app.scroll_max.set(0);
        return waiting(frame, t, inner);
    }
    if chips.is_empty() {
        app.scroll_max.set(0);
        return centered(frame, t, inner, "no hwmon sensors found");
    }

    let lines = list_lines(t, chips, inner.width);
    let max = (lines.len() as u16).saturating_sub(inner.height);
    app.scroll_max.set(max);
    let scroll = app.scroll.min(max);
    frame.render_widget(Paragraph::new(lines).scroll((scroll, 0)), inner);
    // Say there's more, in the bottom border.
    if max > 0 {
        let more = match (scroll > 0, scroll < max) {
            (true, true) => " ↑↓ more ",
            (true, false) => " ↑ more ",
            _ => " ↓ more ",
        };
        let w = more.chars().count() as u16;
        let at = Rect::new(area.right().saturating_sub(w + 2), area.bottom() - 1, w, 1);
        frame.render_widget(Paragraph::new(more).fg(t.muted), at.intersection(area));
    }
}

fn list_lines(t: &Theme, chips: &[Chip], width: u16) -> Vec<Line<'static>> {
    const METER_W: u16 = 8;
    const VALUE_W: usize = 10;
    let label_w = width.saturating_sub(2 + METER_W + 1 + VALUE_W as u16).clamp(6, 24) as usize;
    let mut lines = Vec::new();
    for (i, chip) in chips.iter().enumerate() {
        if i > 0 {
            lines.push(Line::default());
        }
        lines.push(Line::from(Span::styled(chip.name.clone(), Style::new().fg(t.accent).bold())));
        for r in &chip.readings {
            let mut label: String = r.label.chars().take(label_w).collect();
            label = format!("  {label:<label_w$}");
            let mut spans = vec![Span::styled(label, Style::new().fg(t.dim))];
            match r.kind {
                Kind::Temp => spans.extend(meter(t, METER_W, temp_pct(r))),
                _ => spans.push(Span::raw(" ".repeat(METER_W as usize))),
            }
            spans
                .push(Span::styled(format!(" {:>VALUE_W$}", value_text(r)), Style::new().fg(value_color(t, r)).bold()));
            lines.push(Line::from(spans));
        }
    }
    lines
}

/// How close a temperature is to its limit, 0–100. Without limits, 100 °C is full.
fn temp_pct(r: &Reading) -> f64 {
    let top = r.crit.or(r.high).unwrap_or(100.0);
    r.value * 100.0 / top
}

fn value_text(r: &Reading) -> String {
    match r.kind {
        Kind::Temp => format!("{:.1}°C", r.value),
        Kind::Fan => format!("{:.0} RPM", r.value),
        Kind::Power => format!("{:.1} W", r.value),
        Kind::Volt => format!("{:.3} V", r.value),
    }
}

fn value_color(t: &Theme, r: &Reading) -> Color {
    if r.kind != Kind::Temp {
        return t.fg;
    }
    let high = r.high.unwrap_or(85.0);
    match r.crit {
        Some(c) if r.value >= c => t.error,
        _ if r.value >= high => t.warn,
        _ => t.fg,
    }
}

/// Highest value in the part of a history a pane this wide shows.
fn peak(h: &History, width: u16) -> f64 {
    h.last(width as usize * 2).fold(0.0, f64::max)
}

fn framed(
    frame: &mut Frame,
    t: &Theme,
    kind: PaneKind,
    title: &'static str,
    detail: Option<String>,
    area: Rect,
) -> Rect {
    let block = pane(t, kind, title, detail, false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(value: f64, high: Option<f64>, crit: Option<f64>) -> Reading {
        Reading { label: "t".into(), kind: Kind::Temp, value, high, crit }
    }

    #[test]
    fn temperatures_turn_warn_then_error() {
        let t = Theme::entropy();
        assert_eq!(value_color(&t, &temp(50.0, Some(80.0), Some(90.0))), t.fg);
        assert_eq!(value_color(&t, &temp(82.0, Some(80.0), Some(90.0))), t.warn);
        assert_eq!(value_color(&t, &temp(95.0, Some(80.0), Some(90.0))), t.error);
        assert_eq!(value_color(&t, &temp(86.0, None, None)), t.warn);
        assert_eq!(temp_pct(&temp(45.0, None, Some(90.0))), 50.0);
    }

    #[test]
    fn units() {
        let r = |kind, value| Reading { label: String::new(), kind, value, high: None, crit: None };
        assert_eq!(value_text(&r(Kind::Fan, 1135.4)), "1135 RPM");
        assert_eq!(value_text(&r(Kind::Volt, 1.032)), "1.032 V");
        assert_eq!(value_text(&r(Kind::Power, 8.5)), "8.5 W");
        assert_eq!(value_text(&r(Kind::Temp, 38.85)), "38.9°C");
    }
}
