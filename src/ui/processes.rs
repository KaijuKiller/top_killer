//! The Processes page: a sortable, filterable table with GPU columns.

use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Row, Table, TableState};

use super::devices::{bytes, centered};
use super::monitor::waiting;
use super::widgets::pane;
use crate::app::App;
use crate::procs::{ProcInfo, SortKey};
use crate::theme::{PaneKind, Theme};

/// A column: header, sort key (if it sorts), width, right-aligned.
struct Col {
    head: &'static str,
    key: Option<SortKey>,
    width: Constraint,
    right: bool,
}

const fn col(head: &'static str, key: Option<SortKey>, width: u16, right: bool) -> Col {
    Col { head, key, width: Constraint::Length(width), right }
}

pub fn processes_page(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let t = &app.theme;
    let view = &app.procs;
    let Some(snap) = app.metrics.now.as_ref() else {
        let block = pane(t, PaneKind::Processes, "PROCESSES", None, focused);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        return waiting(frame, t, inner);
    };
    let list = view.visible(&snap.procs);
    let arrow = if view.reverse { "▲" } else { "▼" };
    let detail = format!("{} / {} · sort {} {arrow}", list.len(), snap.procs.len(), view.sort.label());
    let block = pane(t, PaneKind::Processes, "PROCESSES", Some(detail), focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let show_filter = view.filtering || !view.filter.is_empty();
    let [filter_area, table_area, footer] =
        Layout::vertical([Constraint::Length(u16::from(show_filter)), Constraint::Min(2), Constraint::Length(1)])
            .areas(inner);
    if show_filter {
        let mut spans = vec![
            Span::styled("/ ", Style::new().fg(t.accent).bold()),
            Span::styled(view.filter.clone(), Style::new().fg(t.bright)),
        ];
        if view.filtering {
            spans.push(Span::styled("█", Style::new().fg(t.accent)));
            spans.push(Span::styled("  Enter keep · Esc clear", Style::new().fg(t.muted)));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), filter_area);
    }

    // Narrow panes drop the less important columns; GPU columns only with GPUs.
    let wide = table_area.width >= 90;
    let gpus = !snap.gpu.gpus.is_empty();
    let mut cols = vec![col("PID", Some(SortKey::Pid), 7, true)];
    if wide {
        cols.push(col("USER", Some(SortKey::User), 10, false));
    }
    cols.push(col("S", None, 1, false));
    if wide {
        cols.push(col("THR", None, 4, true));
    }
    cols.push(col("CPU%", Some(SortKey::Cpu), 6, true));
    cols.push(col("MEM", Some(SortKey::Mem), 9, true));
    if wide {
        cols.push(col("MEM%", None, 5, true));
    }
    if gpus {
        cols.push(col("GPU%", Some(SortKey::Gpu), 5, true));
        cols.push(col("VRAM", Some(SortKey::Vram), 9, true));
    }
    cols.push(Col { head: "COMMAND", key: Some(SortKey::Name), width: Constraint::Fill(1), right: false });

    if list.is_empty() {
        app.proc_rows_area.set(Rect::default());
        let msg = if view.filter.is_empty() { "no processes" } else { "nothing matches the filter" };
        centered(frame, t, table_area, msg);
    } else {
        let header = Row::new(cols.iter().map(|c| {
            let sorted = c.key == Some(view.sort);
            let text = if sorted { format!("{}{arrow}", c.head) } else { c.head.to_string() };
            let line = Line::from(text).fg(if sorted { t.accent } else { t.dim }).bold();
            if c.right { line.right_aligned() } else { line }
        }));
        let mem_total = snap.mem_total.max(1) as f64;
        // Selection (A1): solid `accent` in the focused pane, `select` otherwise.
        let selected = view.index_in(&list);
        let rows = list.iter().enumerate().map(|(i, p)| {
            let on_accent = (focused && Some(i) == selected).then_some(t.on_accent);
            row(t, &cols, p, mem_total, on_accent)
        });
        let selected_style =
            if focused { Style::new().bg(t.accent).fg(t.on_accent).bold() } else { Style::new().bg(t.select) };
        let table = Table::new(rows, cols.iter().map(|c| c.width))
            .header(header)
            .column_spacing(1)
            .row_highlight_style(selected_style);
        let mut state = TableState::default().with_offset(view.offset.get()).with_selected(view.index_in(&list));
        frame.render_stateful_widget(table, table_area, &mut state);
        view.offset.set(state.offset());
        let rows_area = Rect { y: table_area.y + 1, height: table_area.height.saturating_sub(1), ..table_area };
        view.page_rows.set(rows_area.height as usize);
        app.proc_rows_area.set(rows_area);
    }

    frame.render_widget(Paragraph::new(footer_line(t, app)), footer);
    if let Some((pid, name)) = &view.confirm {
        confirm_popup(frame, t, area, *pid, name);
    }
}

/// One process. `on_accent` is set for the selected row of the focused pane,
/// where every cell is drawn in that one colour over the `accent` fill.
fn row<'a>(t: &Theme, cols: &[Col], p: &'a ProcInfo, mem_total: f64, on_accent: Option<Color>) -> Row<'a> {
    let dash = || "—".to_string();
    let cells = cols.iter().map(|c| {
        let line = match c.head {
            "PID" => Line::from(p.pid.to_string()).fg(t.muted),
            "USER" => Line::from(p.user.chars().take(10).collect::<String>()).fg(t.dim),
            "S" => {
                let color = match p.state {
                    'R' => t.ok,
                    'D' => t.warn,
                    'Z' => t.error,
                    _ => t.muted,
                };
                Line::from(p.state.to_string()).fg(color)
            }
            "THR" => Line::from(p.threads.to_string()).fg(t.muted),
            "CPU%" => hot(t, Line::from(format!("{:.1}", p.cpu)), p.cpu >= 50.0),
            "MEM" => Line::from(bytes(p.mem)).fg(t.fg),
            "MEM%" => Line::from(format!("{:.1}", p.mem as f64 * 100.0 / mem_total)).fg(t.dim),
            "GPU%" => hot(t, Line::from(p.gpu.map_or_else(dash, |g| format!("{g:.0}"))), p.gpu.unwrap_or(0.0) >= 50.0),
            "VRAM" => Line::from(p.vram.map_or_else(dash, bytes)).fg(t.fg),
            _ => command(t, p),
        };
        let line = match on_accent {
            Some(color) => {
                let mut line = line.fg(color);
                line.spans.iter_mut().for_each(|s| s.style = s.style.fg(color));
                line
            }
            None => line,
        };
        if c.right { line.right_aligned() } else { line }
    });
    Row::new(cells)
}

/// Busy values stand out.
fn hot<'a>(t: &Theme, line: Line<'a>, is_hot: bool) -> Line<'a> {
    if is_hot { line.fg(t.bright).bold() } else { line.fg(t.fg) }
}

/// `name  /full/command --args`, or `[name]` for kernel threads.
fn command<'a>(t: &Theme, p: &'a ProcInfo) -> Line<'a> {
    if p.cmd.is_empty() {
        return Line::from(Span::styled(format!("[{}]", p.name), Style::new().fg(t.muted)));
    }
    Line::from(vec![
        Span::styled(p.name.as_str(), Style::new().fg(t.fg)),
        Span::raw("  "),
        Span::styled(p.cmd.as_str(), Style::new().fg(t.muted)),
    ])
}

fn footer_line(t: &Theme, app: &App) -> Line<'static> {
    if let Some(msg) = app.procs.current_message() {
        let color = if msg.contains("failed") { t.error } else { t.ok };
        return Line::from(Span::styled(msg.to_string(), Style::new().fg(color)));
    }
    let mut spans = Vec::new();
    for (i, (k, l)) in
        [("↑↓", "select"), ("/", "filter"), ("s", "sort"), ("r", "reverse"), ("c m g p n", "sort by"), ("x", "signal")]
            .into_iter()
            .enumerate()
    {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::new().fg(t.mid)));
        }
        spans.push(Span::styled(k, Style::new().fg(t.key()).bold()));
        spans.push(Span::styled(format!(" {l}"), Style::new().fg(t.muted)));
    }
    Line::from(spans)
}

fn confirm_popup(frame: &mut Frame, t: &Theme, area: Rect, pid: u32, name: &str) {
    let question = format!(" Send SIGTERM to {pid} ({name})? ");
    let w = (question.chars().count() as u16 + 4).clamp(40, area.width);
    let [popup] = Layout::horizontal([Constraint::Length(w)]).flex(Flex::Center).areas(area);
    let [popup] = Layout::vertical([Constraint::Length(5)]).flex(Flex::Center).areas(popup);
    let block = Block::bordered()
        .border_type(t.border_type(true))
        .border_style(Style::new().fg(t.accent))
        .title(Span::styled(" Signal ", Style::new().fg(t.accent).bold()))
        .style(Style::new().bg(t.surface).fg(t.fg));
    let key = |k: &'static str| Span::styled(k, Style::new().fg(t.key()).bold());
    let label = |l: &'static str| Span::styled(l, Style::new().fg(t.muted));
    let lines = vec![
        Line::from(question),
        Line::default(),
        Line::from(vec![
            key(" y"),
            label(" SIGTERM · "),
            Span::styled("K", Style::new().fg(t.bright).bold()),
            label(" SIGKILL · "),
            key("n"),
            label(" cancel"),
        ]),
    ];
    frame.render_widget(Clear, popup);
    frame.render_widget(Paragraph::new(lines).block(block), popup);
}
