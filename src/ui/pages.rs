//! Page bodies. Only About is real so far; the others show what comes next.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use super::widgets::pane;
use crate::app::{App, Focus};
use crate::logo;
use crate::page::Page;
use crate::theme::{PaneKind, Theme};

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Content;
    match app.page {
        Page::About => about(frame, app, area, focused),
        Page::Overview => super::monitor::overview(frame, app, area, focused),
        Page::Cpu => super::monitor::cpu_page(frame, app, area, focused),
        Page::Memory => super::monitor::memory_page(frame, app, area, focused),
        Page::Network => super::devices::network_page(frame, app, area, focused),
        Page::Gpu => super::devices::gpu_page(frame, app, area, focused),
        Page::Sensors => super::sensors::sensors_page(frame, app, area, focused),
        Page::Processes => super::processes::processes_page(frame, app, area, focused),
        page => placeholder(frame, &app.theme, page, area, focused),
    }
}

fn placeholder(frame: &mut Frame, t: &Theme, page: Page, area: Rect, focused: bool) {
    let (kind, next) = match page {
        Page::Disks => (PaneKind::Other, "usage per mount, read and write speeds"),
        Page::About
        | Page::Overview
        | Page::Cpu
        | Page::Memory
        | Page::Network
        | Page::Gpu
        | Page::Sensors
        | Page::Processes => {
            unreachable!("drawn elsewhere")
        }
    };
    let title = page.label().to_uppercase();
    let block = pane(t, kind, &title, None, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let lines = vec![
        Line::from(Span::styled("Not built yet", Style::new().fg(t.fg).bold())),
        Line::raw(""),
        Line::from(Span::styled(next, Style::new().fg(t.muted))),
    ];
    let [mid] = Layout::vertical([Constraint::Length(lines.len() as u16)]).flex(Flex::Center).areas(inner);
    frame.render_widget(Paragraph::new(lines).centered(), mid);
}

fn about(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let info = &app.about;
    let block = pane(t, PaneKind::About, "ABOUT", None, focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    // Logo: `█` cells in bright, everything else in accent.
    let art = logo::for_os(&info.os_id);
    // The art is one block: pad every line by the same amount, never centre lines one by one.
    let indent = art
        .lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let art_lines: Vec<&str> = art.lines.iter().map(|l| l.get(indent..).unwrap_or("")).collect();
    let art_w = art_lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let caption_w = art.caption.map_or(0, |c| c.chars().count());
    let pad = " ".repeat(caption_w.saturating_sub(art_w) / 2);
    let mut logo_lines: Vec<Line> = art_lines
        .into_iter()
        .map(|l| {
            let mut line = logo_line(t, l);
            line.spans.insert(0, Span::raw(pad.clone()));
            line
        })
        .collect();
    if let Some(caption) = art.caption {
        logo_lines.push(Line::raw(""));
        logo_lines.push(Line::from(Span::styled(caption, Style::new().fg(t.dim).bold())).centered());
    }
    let logo_w = art_w.max(caption_w) as u16;

    // Info: user@host, a rule, then `Key  value` rows and the colour blocks.
    const KEY_W: usize = 10;
    let header = format!("{}@{}", info.user, info.host);
    let mut info_lines = vec![
        Line::from(vec![
            Span::styled(info.user.as_str(), Style::new().fg(t.bright).bold()),
            Span::styled("@", Style::new().fg(t.muted)),
            Span::styled(info.host.as_str(), Style::new().fg(t.bright).bold()),
        ]),
        Line::from(Span::styled("─".repeat(header.chars().count()), Style::new().fg(t.mid))),
    ];
    for (key, value) in &info.fields {
        info_lines.push(Line::from(vec![
            Span::styled(format!("{key:<KEY_W$}"), Style::new().fg(t.accent).bold()),
            Span::styled(value.as_str(), Style::new().fg(t.fg)),
        ]));
    }
    info_lines.push(Line::raw(""));
    let swatches = [t.bg, t.surface, t.bar, t.mid, t.accent, t.bright, t.muted, t.fg];
    info_lines.push(Line::from(
        swatches.iter().flat_map(|c| [Span::styled("███", Style::new().fg(*c)), Span::raw(" ")]).collect::<Vec<_>>(),
    ));
    let info_w = info_lines.iter().map(|l| l.width()).max().unwrap_or(0) as u16;

    let gap = 6;
    let h = (logo_lines.len().max(info_lines.len()) as u16).min(inner.height);
    let [row] = Layout::vertical([Constraint::Length(h)]).flex(Flex::Center).areas(inner);
    // Narrow panes drop the logo first, as the guide's Pane layout does with previews.
    if inner.width < logo_w + gap + info_w {
        let [info_area] =
            Layout::horizontal([Constraint::Length(info_w.min(inner.width))]).flex(Flex::Center).areas(row);
        frame.render_widget(Paragraph::new(info_lines), info_area);
        return;
    }
    let [logo_area, _, info_area] =
        Layout::horizontal([Constraint::Length(logo_w), Constraint::Length(gap), Constraint::Length(info_w)])
            .flex(Flex::Center)
            .areas(row);
    let logo_h = logo_lines.len() as u16;
    let [logo_area] = Layout::vertical([Constraint::Length(logo_h)]).flex(Flex::Center).areas(logo_area);
    frame.render_widget(Paragraph::new(logo_lines), logo_area);
    frame.render_widget(Paragraph::new(info_lines), info_area);
}

fn logo_line<'a>(t: &Theme, text: &'a str) -> Line<'a> {
    let mut spans = Vec::new();
    let mut start = 0;
    let mut in_block = None;
    for (i, ch) in text.char_indices() {
        let is_block = ch == '█';
        if in_block != Some(is_block) {
            if let Some(b) = in_block {
                spans.push(styled_run(t, &text[start..i], b));
            }
            start = i;
            in_block = Some(is_block);
        }
    }
    if let Some(b) = in_block {
        spans.push(styled_run(t, &text[start..], b));
    }
    Line::from(spans)
}

fn styled_run<'a>(t: &Theme, s: &'a str, block: bool) -> Span<'a> {
    let color = if block { t.bright } else { t.accent };
    Span::styled(s, Style::new().fg(color).bold())
}
