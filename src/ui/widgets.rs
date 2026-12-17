//! Small building blocks shared by the pages.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Block;

use crate::theme::{PaneKind, Theme};

/// A horizontal meter `width` cells wide for a 0–100 value.
pub fn meter(t: &Theme, width: u16, pct: f64) -> [Span<'static>; 2] {
    let width = width as usize;
    let filled = ((pct.clamp(0.0, 100.0) / 100.0) * width as f64).round() as usize;
    [
        Span::styled("█".repeat(filled), Style::new().fg(t.meter_color(pct))),
        Span::styled("█".repeat(width - filled), Style::new().fg(t.raised)),
    ]
}

/// A boxed pane with its title in the top border and an optional detail on the right.
///
/// Calm themes put the title in the pane's colour; Bright themes draw it as a
/// badge (white on `bar`, or on `accent` when focused) with a heavy border.
pub fn pane<'a>(t: &Theme, kind: PaneKind, title: &'a str, detail: Option<String>, focused: bool) -> Block<'a> {
    let title_span = if t.bright_details {
        let bg = if focused { t.accent } else { t.bar };
        Span::styled(format!(" {title} "), Style::new().fg(t.on_accent).bg(bg).bold())
    } else {
        Span::styled(format!(" {title} "), Style::new().fg(t.pane_title(kind)).bold())
    };
    let mut block = Block::bordered()
        .border_type(t.border_type(focused))
        .border_style(Style::new().fg(t.pane_border(kind, focused)))
        .title(Line::from(title_span))
        .style(Style::new().bg(t.bg).fg(t.fg));
    if let Some(detail) = detail {
        block = block.title(Line::from(Span::styled(format!(" {detail} "), Style::new().fg(t.muted))).right_aligned());
    }
    block
}
