//! Application state and the main loop.

use std::cell::Cell;
use std::io::stdout;
use std::time::Duration;

use color_eyre::Result;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton,
    MouseEvent, MouseEventKind,
};
use ratatui::crossterm::execute;
use ratatui::layout::{Position, Rect};
use sysinfo::System;

use std::sync::mpsc::Receiver;

use crate::about::AboutInfo;
use crate::collect::{self, Snapshot};
use crate::config::Config;
use crate::metrics::Metrics;
use crate::page::Page;
use crate::theme::{Theme, ThemeKind};
use crate::ui;

/// Which area keys go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Menu,
    Content,
}

pub struct App {
    pub page: Page,
    pub focus: Focus,
    pub theme: Theme,
    pub show_help: bool,
    pub refresh: Duration,
    pub about: AboutInfo,
    pub metrics: Metrics,
    /// CPU model, for pane titles.
    pub cpu_brand: String,
    /// Top of the frequency graph, when cpufreq says.
    pub cpu_max_mhz: Option<u64>,
    samples: Receiver<Snapshot>,
    /// Where each menu row was last drawn, for mouse clicks.
    pub menu_hits: Vec<(Rect, Page)>,
    /// How far the page's scrollable list is scrolled, and how far it can go
    /// (set while drawing, since only drawing knows the height).
    pub scroll: u16,
    pub scroll_max: Cell<u16>,
    running: bool,
}

impl App {
    pub fn new(config: &Config) -> Result<Self> {
        let sys = System::new_all()?;
        Ok(App {
            page: Page::Overview,
            focus: Focus::Menu,
            theme: config.theme_kind().theme(),
            show_help: false,
            refresh: Duration::from_millis(config.refresh_ms()),
            about: AboutInfo::collect(&sys),
            metrics: Metrics::default(),
            cpu_brand: sys.cpus().first().map(|c| collect::short_cpu_name(c.brand())).unwrap_or_default(),
            cpu_max_mhz: crate::sensors::max_cpu_mhz(std::path::Path::new("/sys")),
            samples: collect::spawn(Duration::from_millis(config.refresh_ms()))?,
            menu_hits: Vec::new(),
            scroll: 0,
            scroll_max: Cell::new(0),
            running: true,
        })
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        execute!(stdout(), EnableMouseCapture)?;
        let result = self.event_loop(terminal);
        execute!(stdout(), DisableMouseCapture)?;
        result
    }

    fn event_loop(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        // Redraw at least this often so clocks and (later) graphs move.
        let tick = self.refresh.min(Duration::from_millis(250));
        while self.running {
            while let Ok(sample) = self.samples.try_recv() {
                self.metrics.update(sample);
            }
            terminal.draw(|frame| ui::draw(frame, self))?;
            if event::poll(tick)? {
                match event::read()? {
                    Event::Key(key) if key.kind == KeyEventKind::Press => self.on_key(key),
                    Event::Mouse(mouse) => self.on_mouse(mouse),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let page = self.page;
        self.handle_key(key);
        self.reset_scroll_if_moved(page);
    }

    /// A new page starts at the top.
    fn reset_scroll_if_moved(&mut self, from: Page) {
        if self.page != from {
            self.scroll = 0;
            self.scroll_max.set(0);
        }
    }

    fn scroll_by(&mut self, delta: i32) {
        let max = i32::from(self.scroll_max.get());
        self.scroll = (i32::from(self.scroll) + delta).clamp(0, max) as u16;
    }

    fn handle_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if self.show_help {
            // Any of these closes the help popup; nothing else gets through it.
            if matches!(key.code, KeyCode::Esc | KeyCode::F(1) | KeyCode::Char('?') | KeyCode::Char('q')) {
                self.show_help = false;
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') if ctrl => self.running = false,
            KeyCode::Char('c') if ctrl => self.running = false,
            KeyCode::Char('q') => self.running = false,
            KeyCode::F(1) | KeyCode::Char('?') => self.show_help = true,
            KeyCode::Tab | KeyCode::BackTab => {
                self.focus = match self.focus {
                    Focus::Menu => Focus::Content,
                    Focus::Content => Focus::Menu,
                }
            }
            KeyCode::Esc => self.focus = Focus::Menu,
            KeyCode::Char('t') => self.set_theme(self.theme.kind.next()),
            KeyCode::Char(c @ '1'..='9') => {
                if let Some(page) = c.to_digit(10).and_then(|n| Page::from_number(n as usize)) {
                    self.page = page;
                }
            }
            KeyCode::Up | KeyCode::Char('k') if self.focus == Focus::Menu => self.page = self.page.prev(),
            KeyCode::Down | KeyCode::Char('j') if self.focus == Focus::Menu => self.page = self.page.next(),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') if self.focus == Focus::Menu => {
                self.focus = Focus::Content
            }
            KeyCode::Left | KeyCode::Char('h') if self.focus == Focus::Content => self.focus = Focus::Menu,
            KeyCode::Up | KeyCode::Char('k') => self.scroll_by(-1),
            KeyCode::Down | KeyCode::Char('j') => self.scroll_by(1),
            KeyCode::PageUp => self.scroll_by(-10),
            KeyCode::PageDown => self.scroll_by(10),
            KeyCode::Home => self.scroll = 0,
            KeyCode::End => self.scroll = self.scroll_max.get(),
            _ => {}
        }
    }

    fn on_mouse(&mut self, mouse: MouseEvent) {
        let page = self.page;
        self.handle_mouse(mouse);
        self.reset_scroll_if_moved(page);
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        if self.show_help {
            return;
        }
        let pos = Position::new(mouse.column, mouse.row);
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, page)) = self.menu_hits.iter().find(|(r, _)| r.contains(pos)) {
                    self.page = *page;
                    self.focus = Focus::Menu;
                }
            }
            MouseEventKind::ScrollDown if self.focus == Focus::Menu => self.page = self.page.next(),
            MouseEventKind::ScrollUp if self.focus == Focus::Menu => self.page = self.page.prev(),
            MouseEventKind::ScrollDown => self.scroll_by(3),
            MouseEventKind::ScrollUp => self.scroll_by(-3),
            _ => {}
        }
    }

    pub fn set_theme(&mut self, kind: ThemeKind) {
        self.theme = kind.theme();
    }

    #[cfg(test)]
    pub fn running(&self) -> bool {
        self.running
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(app: &mut App, code: KeyCode) {
        app.on_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    #[test]
    fn keys_move_between_pages() {
        let mut app = App::new(&Config::default()).unwrap();
        press(&mut app, KeyCode::Char('9'));
        assert_eq!(app.page, Page::About);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.page, Page::Overview);
        press(&mut app, KeyCode::Up);
        assert_eq!(app.page, Page::About);
    }

    #[test]
    fn help_swallows_keys_until_closed() {
        let mut app = App::new(&Config::default()).unwrap();
        press(&mut app, KeyCode::F(1));
        press(&mut app, KeyCode::Char('3'));
        assert_eq!(app.page, Page::Overview);
        press(&mut app, KeyCode::Esc);
        assert!(!app.show_help);
        press(&mut app, KeyCode::Char('q'));
        assert!(!app.running());
    }

    #[test]
    fn theme_cycles() {
        let mut app = App::new(&Config::default()).unwrap();
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.theme.kind, ThemeKind::EntropyBright);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.theme.kind, ThemeKind::Classic);
    }
}
