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

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

use crate::about::AboutInfo;
use crate::collect::{self, Snapshot};
use crate::config::Config;
use crate::metrics::Metrics;
use crate::page::Page;
use crate::procs::{self as procs_mod, ProcView, Sig, SortKey};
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
    pub procs: ProcView,
    /// Where the process rows were last drawn, for mouse clicks.
    pub proc_rows_area: Cell<Rect>,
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
            procs: ProcView::default(),
            proc_rows_area: Cell::new(Rect::default()),
            running: true,
        })
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        listen_for_palette_changes();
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
            if PALETTE_CHANGED.swap(false, Ordering::Relaxed) && self.theme.kind == ThemeKind::System {
                self.theme = Theme::system();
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
        if ctrl && matches!(key.code, KeyCode::Char('q') | KeyCode::Char('c')) {
            self.running = false;
            return;
        }
        if self.procs.confirm.is_some() {
            return self.on_confirm_key(key.code);
        }
        if self.procs.filtering {
            return self.on_filter_key(key.code);
        }
        if key.code == KeyCode::Char('/') {
            // Filter is a Processes thing; `/` from anywhere goes there.
            self.page = Page::Processes;
            self.focus = Focus::Content;
            self.procs.filtering = true;
            return;
        }
        if self.page == Page::Processes && self.on_process_key(key.code) {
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

    /// Keys for the Processes page. Returns whether the key was used.
    fn on_process_key(&mut self, code: KeyCode) -> bool {
        let content = self.focus == Focus::Content;
        let sort = match code {
            KeyCode::Char('c') => Some(SortKey::Cpu),
            KeyCode::Char('m') => Some(SortKey::Mem),
            KeyCode::Char('g') => Some(SortKey::Gpu),
            KeyCode::Char('v') => Some(SortKey::Vram),
            KeyCode::Char('p') => Some(SortKey::Pid),
            KeyCode::Char('n') => Some(SortKey::Name),
            KeyCode::Char('u') => Some(SortKey::User),
            _ => None,
        };
        if let Some(key) = sort {
            self.procs.set_sort(key);
            return true;
        }
        let page = self.procs.page_rows.get().max(1) as isize;
        let step = match code {
            KeyCode::Char('s') => {
                self.procs.sort = self.procs.sort.next();
                self.procs.reverse = false;
                return true;
            }
            KeyCode::Char('r') => {
                self.procs.reverse = !self.procs.reverse;
                return true;
            }
            KeyCode::Esc if content && !self.procs.filter.is_empty() => {
                self.procs.filter.clear();
                return true;
            }
            KeyCode::Char('x') | KeyCode::Delete if content => {
                self.ask_to_signal();
                return true;
            }
            KeyCode::Up | KeyCode::Char('k') if content => -1,
            KeyCode::Down | KeyCode::Char('j') if content => 1,
            KeyCode::PageUp if content => -page,
            KeyCode::PageDown if content => page,
            KeyCode::Home if content => isize::MIN / 2,
            KeyCode::End if content => isize::MAX / 2,
            _ => return false,
        };
        self.move_selection(step);
        true
    }

    fn move_selection(&mut self, delta: isize) {
        let Some(snap) = self.metrics.now.as_ref() else { return };
        let list = self.procs.visible(&snap.procs);
        self.procs.step(&list, delta);
    }

    fn ask_to_signal(&mut self) {
        let Some(snap) = self.metrics.now.as_ref() else { return };
        let list = self.procs.visible(&snap.procs);
        if let Some(i) = self.procs.sync(&list) {
            let p = list[i];
            self.procs.confirm = Some((p.pid, p.name.clone()));
        }
    }

    fn on_confirm_key(&mut self, code: KeyCode) {
        let sig = match code {
            KeyCode::Char('y') | KeyCode::Enter => Sig::Term,
            KeyCode::Char('K') => Sig::Kill,
            KeyCode::Char('n') | KeyCode::Esc | KeyCode::Char('q') => {
                self.procs.confirm = None;
                return;
            }
            _ => return,
        };
        if let Some((pid, name)) = self.procs.confirm.take() {
            let msg = match procs_mod::send_signal(pid, sig) {
                Ok(()) => format!("sent {} to {pid} ({name})", sig.name()),
                Err(e) => format!("{} to {pid} failed: {e}", sig.name()),
            };
            self.procs.say(msg);
        }
    }

    fn on_filter_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter => self.procs.filtering = false,
            KeyCode::Esc => {
                self.procs.filtering = false;
                self.procs.filter.clear();
            }
            KeyCode::Backspace => {
                self.procs.filter.pop();
            }
            KeyCode::Char(c) => self.procs.filter.push(c),
            _ => {}
        }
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
                } else if self.page == Page::Processes && self.proc_rows_area.get().contains(pos) {
                    let row = (pos.y - self.proc_rows_area.get().y) as usize + self.procs.offset.get();
                    if let Some(snap) = self.metrics.now.as_ref() {
                        let list = self.procs.visible(&snap.procs);
                        self.procs.select_at(&list, row);
                    }
                    self.focus = Focus::Content;
                }
            }
            MouseEventKind::ScrollDown if self.page == Page::Processes && self.focus == Focus::Content => {
                self.move_selection(3)
            }
            MouseEventKind::ScrollUp if self.page == Page::Processes && self.focus == Focus::Content => {
                self.move_selection(-3)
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

/// Set by SIGUSR1, which Entropy_OS Settings sends when the desktop palette
/// changes (style guide A4); the System theme then reads it again.
static PALETTE_CHANGED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_sigusr1(_: libc::c_int) {
    PALETTE_CHANGED.store(true, Ordering::Relaxed);
}

fn listen_for_palette_changes() {
    let handler: extern "C" fn(libc::c_int) = on_sigusr1;
    // SAFETY: the handler only stores to an atomic, which is signal-safe.
    unsafe { libc::signal(libc::SIGUSR1, handler as libc::sighandler_t) };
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
        assert_eq!(app.theme.kind, ThemeKind::System);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.theme.kind, ThemeKind::Classic);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.theme.kind, ThemeKind::ENTROPY);
        press(&mut app, KeyCode::Char('t'));
        assert_eq!(app.theme.kind.name(), "entropy bright");
    }
}
