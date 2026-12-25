//! Interactive terminal UI built on ratatui + crossterm.

use crate::config::{Config, SortColumn};
use crate::discovery::{self, Discovery};
use crate::errors::Result;
use crate::management::{self, ProcessIdentity};
use crate::model::{sort_entries, ProcessInfo, SocketEntry, SocketFilter, SocketStats};
use crate::process::{ProcessDetails, ProcessTable};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Row, Table, TableState, Wrap};
use ratatui::Terminal;
use std::io;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const CYAN: Color = Color::Cyan;
const DIM: Color = Color::DarkGray;
const ACCENT: Color = Color::Rgb(0, 200, 220);

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Dashboard,
    Connections,
    Manage,
}

impl View {
    const ALL: [View; 3] = [View::Dashboard, View::Connections, View::Manage];
    fn title(self) -> &'static str {
        match self {
            View::Dashboard => "Sockets",
            View::Connections => "Connections",
            View::Manage => "Processes",
        }
    }
}

#[derive(Clone)]
enum Dialog {
    None,
    Inspector(u32),
    KillConfirm(ProcessIdentity, ProcessDetails),
    Help,
    Settings,
    SearchPrompt,
    PortPrompt,
    PortView(u16, Vec<SocketEntry>),
    #[allow(dead_code)]
    QuitConfirm,
    #[allow(dead_code)]
    Status(String),
}

/// Worker message: a finished discovery pass.
pub(crate) enum WorkerMsg {
    Discovery(Box<Discovery>),
    Error(String),
}

pub struct App {
    cfg: Config,
    view: View,
    dialog: Dialog,
    entries: Vec<SocketEntry>,
    table: Option<ProcessTable>,
    stats: SocketStats,
    filter: SocketFilter,
    sort: SortColumn,
    sort_desc: bool,
    selected: usize,
    scroll: u16,
    table_state: TableState,
    last_refresh: Option<Instant>,
    refreshing: bool,
    rx: Receiver<WorkerMsg>,
    worker_tx: std::sync::mpsc::Sender<WorkerMsg>,
    status: Option<(String, Instant)>,
    search_buf: String,
    port_buf: String,
    settings_field: usize,
    quit: bool,
}

pub fn run() -> Result<()> {
    let cfg = Config::load().unwrap_or_default();
    let mut app = App::new(cfg);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = app.event_loop(&mut terminal);

    // Always restore the terminal, even on error/panic-path returns.
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen);
    let _ = terminal.show_cursor();

    result
}

impl App {
    pub fn new(cfg: Config) -> Self {
        let (tx, rx) = channel();
        // Kick off the first discovery immediately in a worker thread.
        spawn_discovery(tx.clone());
        let mut app = Self {
            cfg,
            view: View::Dashboard,
            dialog: Dialog::None,
            entries: Vec::new(),
            table: None,
            stats: SocketStats::default(),
            filter: SocketFilter::default(),
            sort: SortColumn::LocalPort,
            sort_desc: false,
            selected: 0,
            scroll: 0,
            table_state: TableState::default(),
            last_refresh: None,
            refreshing: true,
            rx,
            worker_tx: tx,
            status: None,
            search_buf: String::new(),
            port_buf: String::new(),
            settings_field: 0,
            quit: false,
        };
        app.sort = app.cfg.sort_column;
        app.sort_desc = app.cfg.sort_descending;
        app.filter.protocol = app.cfg.default_protocol;
        app.filter.state = app.cfg.default_state;
        app
    }

    fn event_loop(&mut self, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        let tick = Duration::from_millis(100);
        let mut last_auto_refresh = Instant::now();
        loop {
            terminal.draw(|f| self.render(f))?;
            // Auto-refresh on the configured interval. Runs on the worker
            // thread, so a slow discovery never blocks input or rendering.
            let interval = Duration::from_millis(self.cfg.refresh_interval_ms.max(500));
            if !self.refreshing && last_auto_refresh.elapsed() >= interval {
                last_auto_refresh = Instant::now();
                self.spawn_refresh(false);
            }
            if event::poll(tick)? {
                if let Event::Key(key) = event::read()? {
                    if key.kind != crossterm::event::KeyEventKind::Release {
                        self.handle_key(key);
                    }
                }
            }
            self.drain_worker();
            if self.quit {
                break;
            }
        }
        Ok(())
    }

    fn drain_worker(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.refreshing = false;
            match msg {
                WorkerMsg::Discovery(d) => {
                    self.entries = d.entries;
                    self.table = Some(d.table);
                    self.last_refresh = Some(Instant::now());
                    self.clamp_selection();
                    self.apply_view_filter();
                }
                WorkerMsg::Error(e) => {
                    self.set_status(format!("refresh error: {e}"));
                }
            }
        }
    }

    /// The entries currently shown depend on the active view.
    fn view_entries(&self) -> Vec<SocketEntry> {
        let base: Vec<SocketEntry> = match self.view {
            View::Dashboard => self.entries.clone(),
            View::Connections => self
                .entries
                .iter()
                .filter(|e| e.remote_addr.is_some())
                .cloned()
                .collect(),
            View::Manage => {
                // Deduplicate to one row per PID for the manage view.
                let mut seen = std::collections::HashSet::new();
                let mut rows = Vec::new();
                for e in &self.entries {
                    if let Some(pid) = e.pid {
                        if seen.insert(pid) {
                            rows.push(e.clone());
                        }
                    }
                }
                rows
            }
        };
        let mut filtered: Vec<SocketEntry> = base
            .into_iter()
            .filter(|e| self.filter.matches(e))
            .collect();
        if let Dialog::PortView(_, ref port_entries) = self.dialog {
            // Port view dialog renders its own list; keep table in sync anyway.
            filtered = port_entries.clone();
        }
        sort_entries(&mut filtered, self.sort, self.sort_desc);
        filtered
    }

    fn apply_view_filter(&mut self) {
        self.clamp_selection();
    }

    fn clamp_selection(&mut self) {
        let len = self.view_entries_len();
        if self.selected >= len {
            self.selected = len.saturating_sub(1);
        }
    }

    fn view_entries_len(&self) -> usize {
        // cheap length without cloning: replicate view_entries filtering count
        let base_iter: Box<dyn Iterator<Item = &SocketEntry>> = match self.view {
            View::Dashboard => Box::new(self.entries.iter()),
            View::Connections => Box::new(self.entries.iter().filter(|e| e.remote_addr.is_some())),
            View::Manage => Box::new(self.entries.iter().filter(|e| e.pid.is_some())),
        };
        // Manage dedups by pid; approximate upper bound is fine for clamping,
        // exact length computed in view_entries for rendering.
        if self.view == View::Manage {
            let mut seen = std::collections::HashSet::new();
            base_iter
                .filter(|e| self.filter.matches(e))
                .filter_map(|e| e.pid)
                .filter(|p| seen.insert(*p))
                .count()
        } else {
            base_iter.filter(|e| self.filter.matches(e)).count()
        }
    }

    fn current_entries(&self) -> Vec<SocketEntry> {
        self.view_entries()
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status = Some((msg.into(), Instant::now()));
    }

    // ---------------- input handling ----------------

    fn handle_key(&mut self, key: KeyEvent) {
        // Ctrl+C always quits, even inside dialogs and text prompts.
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'))
        {
            self.quit = true;
            return;
        }
        // Dialog input takes precedence.
        if !matches!(self.dialog, Dialog::None) {
            self.handle_dialog_key(key);
            return;
        }
        self.handle_main_key(key);
    }

    fn handle_main_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('Q') if !ctrl => self.quit = true,
            KeyCode::Char('r') | KeyCode::Char('R') => self.request_refresh(),
            KeyCode::Char('/') => self.dialog = Dialog::SearchPrompt,
            KeyCode::Enter => self.open_inspector(),
            // 'k' (either case) opens the termination dialog. It requires
            // explicit 'y' confirmation, so vim-style 'k' navigation was
            // sacrificed for the far more common kill binding.
            KeyCode::Char('k') | KeyCode::Char('K') => self.open_kill_confirm(),
            KeyCode::Char('p') | KeyCode::Char('P') => self.dialog = Dialog::PortPrompt,
            KeyCode::Char('?') => self.dialog = Dialog::Help,
            KeyCode::Char(',') => self.dialog = Dialog::Settings,
            KeyCode::Char('s') => {
                self.sort = next_sort(self.sort);
                self.persist_sort();
            }
            KeyCode::Char('S') => {
                self.sort = prev_sort(self.sort);
                self.persist_sort();
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                self.sort_desc = !self.sort_desc;
                self.persist_sort();
            }
            KeyCode::Char('1') => self.set_view(View::Dashboard),
            KeyCode::Char('2') => self.set_view(View::Connections),
            KeyCode::Char('3') => self.set_view(View::Manage),
            KeyCode::Tab => {
                let idx = View::ALL.iter().position(|v| *v == self.view).unwrap_or(0);
                self.set_view(View::ALL[(idx + 1) % View::ALL.len()]);
            }
            KeyCode::BackTab => {
                let idx = View::ALL.iter().position(|v| *v == self.view).unwrap_or(0);
                let n = View::ALL.len();
                self.set_view(View::ALL[(idx + n - 1) % n]);
            }
            KeyCode::Esc => {
                self.filter = SocketFilter {
                    protocol: self.cfg.default_protocol,
                    state: self.cfg.default_state,
                    ..Default::default()
                };
                self.set_status("filters cleared");
            }
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Down | KeyCode::Char('j') if !ctrl => self.move_selection(1),
            KeyCode::PageUp => self.move_selection(-10),
            KeyCode::PageDown => self.move_selection(10),
            KeyCode::Home => self.selected = 0,
            KeyCode::End => {
                self.selected = self.view_entries_len().saturating_sub(1);
            }
            _ => {}
        }
    }

    fn handle_dialog_key(&mut self, key: KeyEvent) {
        // Only unmodified (or Shift) characters go into text buffers —
        // otherwise Ctrl/Alt combos would insert stray characters.
        let plain_char = key.modifiers.is_empty() || key.modifiers == KeyModifiers::SHIFT;
        match &mut self.dialog {
            Dialog::SearchPrompt => match key.code {
                KeyCode::Enter => {
                    let q = self.search_buf.trim().to_string();
                    self.filter.search = if q.is_empty() { None } else { Some(q) };
                    self.search_buf.clear();
                    self.dialog = Dialog::None;
                    self.selected = 0;
                    self.set_status("search applied");
                }
                KeyCode::Esc => {
                    self.search_buf.clear();
                    self.dialog = Dialog::None;
                }
                KeyCode::Backspace => {
                    self.search_buf.pop();
                }
                KeyCode::Char(c) if plain_char => self.search_buf.push(c),
                _ => {}
            },
            Dialog::PortPrompt => match key.code {
                KeyCode::Enter => {
                    let port: Option<u16> = self.port_buf.trim().parse().ok();
                    self.port_buf.clear();
                    if let Some(p) = port {
                        if let Ok(entries) = discovery::sockets_on_port(p) {
                            self.dialog = Dialog::PortView(p, entries);
                        } else {
                            self.dialog = Dialog::None;
                        }
                    } else {
                        self.dialog = Dialog::None;
                    }
                }
                KeyCode::Esc => {
                    self.port_buf.clear();
                    self.dialog = Dialog::None;
                }
                KeyCode::Backspace => {
                    self.port_buf.pop();
                }
                KeyCode::Char(c) if c.is_ascii_digit() && plain_char => self.port_buf.push(c),
                _ => {}
            },
            Dialog::Inspector(_) | Dialog::PortView(_, _) | Dialog::Help | Dialog::Status(_) => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                    self.dialog = Dialog::None;
                }
            }
            Dialog::KillConfirm(_, _) => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => self.confirm_kill(),
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    self.dialog = Dialog::None;
                }
                _ => {}
            },
            Dialog::QuitConfirm => match key.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => self.quit = true,
                _ => self.dialog = Dialog::None,
            },
            Dialog::Settings => self.handle_settings_key(key),
            Dialog::None => {}
        }
    }

    fn handle_settings_key(&mut self, key: KeyEvent) {
        const FIELDS: usize = 5;
        match key.code {
            KeyCode::Esc => {
                let _ = self.cfg.save();
                self.dialog = Dialog::None;
            }
            KeyCode::Up => {
                self.settings_field = self.settings_field.saturating_sub(1);
            }
            KeyCode::Down => {
                self.settings_field = (self.settings_field + 1) % FIELDS;
            }
            KeyCode::Char('q') => {
                let _ = self.cfg.save();
                self.dialog = Dialog::None;
            }
            KeyCode::Enter | KeyCode::Char(' ') => match self.settings_field {
                0 => {
                    // cycle refresh interval presets
                    let presets = [500u64, 1000, 2000, 5000, 10000];
                    let cur = self.cfg.refresh_interval_ms;
                    let next = presets
                        .iter()
                        .find(|&&p| p > cur)
                        .copied()
                        .unwrap_or(presets[0]);
                    self.cfg.refresh_interval_ms = next;
                }
                1 => {
                    self.cfg.sort_column = next_sort(self.cfg.sort_column);
                    self.sort = self.cfg.sort_column;
                }
                2 => {
                    self.cfg.sort_descending = !self.cfg.sort_descending;
                    self.sort_desc = self.cfg.sort_descending;
                }
                3 => {
                    self.cfg.compact_header = !self.cfg.compact_header;
                }
                4 => {
                    self.cfg.show_help_bar = !self.cfg.show_help_bar;
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let len = self.view_entries_len();
        if len == 0 {
            return;
        }
        let cur = self.selected as isize;
        let next = (cur + delta).clamp(0, len as isize - 1) as usize;
        self.selected = next;
    }

    fn set_view(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            self.selected = 0;
            self.scroll = 0;
        }
    }

    fn persist_sort(&mut self) {
        self.cfg.sort_column = self.sort;
        self.cfg.sort_descending = self.sort_desc;
        let _ = self.cfg.save();
    }

    fn request_refresh(&mut self) {
        self.spawn_refresh(true);
    }

    /// Spawn a discovery pass on the worker thread. `announce` controls
    /// whether the transient "refreshing…" status is shown — automatic
    /// interval refreshes stay silent to avoid status spam.
    fn spawn_refresh(&mut self, announce: bool) {
        if self.refreshing {
            return;
        }
        self.refreshing = true;
        let tx = self.worker_tx.clone();
        std::thread::spawn(move || match discovery::discover_full() {
            Ok(d) => {
                let _ = tx.send(WorkerMsg::Discovery(Box::new(d)));
            }
            Err(e) => {
                let _ = tx.send(WorkerMsg::Error(e.to_string()));
            }
        });
        if announce {
            self.set_status("refreshing…");
        }
    }

    fn open_inspector(&mut self) {
        let entries = self.current_entries();
        if let Some(e) = entries.get(self.selected) {
            if let Some(pid) = e.pid {
                self.dialog = Dialog::Inspector(pid);
            } else {
                self.set_status("no owning process for this socket");
            }
        }
    }

    fn open_kill_confirm(&mut self) {
        let entries = self.current_entries();
        if let Some(e) = entries.get(self.selected) {
            if let Some(pid) = e.pid {
                if let Some(details) = self.table.as_ref().and_then(|t| t.details(pid)) {
                    let identity = ProcessIdentity::from(&details);
                    self.dialog = Dialog::KillConfirm(identity, details);
                } else {
                    self.set_status("process details unavailable");
                }
            } else {
                self.set_status("no owning process for this socket");
            }
        }
    }

    fn confirm_kill(&mut self) {
        if let Dialog::KillConfirm(identity, _) = self.dialog.clone() {
            let result = self
                .table
                .as_mut()
                .map(|t| management::terminate(t, &identity, true, Duration::from_secs(5)));
            match result {
                Some(Ok(())) => {
                    self.set_status(format!("terminated pid {}", identity.pid));
                    self.request_refresh();
                }
                Some(Err(e)) => self.set_status(format!("terminate failed: {e}")),
                None => self.set_status("no process table available"),
            }
        }
        self.dialog = Dialog::None;
    }

    // ---------------- rendering ----------------

    fn render(&self, f: &mut ratatui::Frame) {
        let area = f.area();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(if self.cfg.compact_header { 1 } else { 3 }),
                Constraint::Length(1),
                Constraint::Min(3),
                Constraint::Length(if self.cfg.show_help_bar { 1 } else { 0 }),
            ])
            .split(area);

        self.render_header(f, chunks[0]);
        self.render_tabs(f, chunks[1]);
        self.render_table(f, chunks[2]);
        if self.cfg.show_help_bar {
            self.render_footer(f, chunks[3]);
        }

        // Dialog overlay.
        match &self.dialog {
            Dialog::None => {}
            Dialog::Inspector(pid) => self.render_inspector(f, area, *pid),
            Dialog::KillConfirm(_, details) => self.render_kill_confirm(f, area, details),
            Dialog::Help => self.render_help(f, area),
            Dialog::Settings => self.render_settings(f, area),
            Dialog::SearchPrompt => self.render_prompt(
                f,
                area,
                "search",
                &self.search_buf,
                "Enter: apply · Esc: cancel",
            ),
            Dialog::PortPrompt => self.render_prompt(
                f,
                area,
                "port",
                &self.port_buf,
                "Enter: inspect · Esc: cancel",
            ),
            Dialog::PortView(port, entries) => self.render_port_view(f, area, *port, entries),
            Dialog::QuitConfirm => self.render_quit(f, area),
            Dialog::Status(msg) => {
                let block = Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(CYAN))
                    .title(" Status ")
                    .style(Style::default().bg(Color::Black));
                let p = Paragraph::new(msg.clone()).block(block);
                let area = centered_rect(60, 20, area);
                f.render_widget(Clear, area);
                f.render_widget(p, area);
            }
        }
    }

    fn render_header(&self, f: &mut ratatui::Frame, area: Rect) {
        let refresh_txt = self
            .last_refresh
            .map(|t| format!("{}s ago", t.elapsed().as_secs()))
            .unwrap_or_else(|| "never".into());
        let status_txt = if self.refreshing {
            "refreshing…"
        } else {
            "live"
        };
        let title = Line::from(vec![
            Span::styled(
                " PortNet ",
                Style::default()
                    .fg(Color::Black)
                    .bg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {status_txt} • refreshed {refresh_txt}"),
                Style::default().fg(DIM),
            ),
        ]);
        let stats = Line::from(vec![
            Span::styled(
                format!(" {} sockets", self.stats.total),
                Style::default().fg(CYAN),
            ),
            Span::styled(
                format!("  {} tcp", self.stats.tcp),
                Style::default().fg(Color::White),
            ),
            Span::styled(
                format!("  {} udp", self.stats.udp),
                Style::default().fg(Color::White),
            ),
            Span::styled(
                format!("  {} listen", self.stats.listening),
                Style::default().fg(ACCENT),
            ),
            Span::styled(
                format!("  {} procs", self.stats.processes),
                Style::default().fg(ACCENT),
            ),
        ]);
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .border_style(Style::default().fg(Color::DarkGray));
        let inner = block.inner(area);
        f.render_widget(block, area);
        f.render_widget(Paragraph::new(title), Rect { height: 1, ..inner });
        if !self.cfg.compact_header {
            f.render_widget(
                Paragraph::new(stats),
                Rect {
                    y: inner.y + 1,
                    height: 1,
                    ..inner
                },
            );
        }
    }

    fn render_tabs(&self, f: &mut ratatui::Frame, area: Rect) {
        let tab_spans: Vec<Span> = [View::Dashboard, View::Connections, View::Manage]
            .iter()
            .map(|v| {
                let label = format!(" {} ", v.title());
                if *v == self.view {
                    Span::styled(
                        label,
                        Style::default()
                            .fg(Color::Black)
                            .bg(CYAN)
                            .add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::styled(label, Style::default().fg(DIM))
                }
            })
            .collect();
        let filter_bits: Vec<String> = [
            self.filter.protocol.map(|p| p.as_str().to_string()),
            self.filter.state.map(|s| s.as_str().to_string()),
            self.filter.search.clone(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let filter_txt = if filter_bits.is_empty() {
            String::new()
        } else {
            format!("   filters: {}", filter_bits.join(" "))
        };
        let mut spans: Vec<Span> = vec![Span::raw(" 1 ")];
        spans.extend(tab_spans.iter().take(1).cloned());
        spans.push(Span::styled(" 2 ", Style::default().fg(DIM)));
        spans.extend(tab_spans.iter().skip(1).take(1).cloned());
        spans.push(Span::styled(" 3 ", Style::default().fg(DIM)));
        spans.extend(tab_spans.iter().skip(2).take(1).cloned());
        spans.push(Span::styled(filter_txt, Style::default().fg(ACCENT)));
        spans.push(Span::styled(
            format!(
                "   sort: {} {}",
                self.sort.label(),
                if self.sort_desc { "↓" } else { "↑" }
            ),
            Style::default().fg(DIM),
        ));
        let line = Line::from(spans);
        f.render_widget(Paragraph::new(line), area);
    }

    fn render_table(&self, f: &mut ratatui::Frame, area: Rect) {
        let entries = self.current_entries();
        let widths = match self.view {
            View::Manage => vec![
                Constraint::Length(8),
                Constraint::Length(24),
                Constraint::Length(10),
                Constraint::Length(14),
                Constraint::Min(10),
            ],
            _ => vec![
                Constraint::Length(8),
                Constraint::Length(20),
                Constraint::Length(9),
                Constraint::Length(16),
                Constraint::Length(9),
                Constraint::Length(16),
                Constraint::Length(6),
                Constraint::Length(13),
                Constraint::Min(8),
            ],
        };
        let header = match self.view {
            View::Manage => Row::new(vec!["PID", "NAME", "SOCKETS", "USER", "EXE"])
                .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
            _ => Row::new(vec![
                "PID", "PROCESS", "L.PORT", "L.ADDR", "R.PORT", "R.ADDR", "PROTO", "STATE", "USER",
            ])
            .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
        };
        let mut rows = Vec::with_capacity(entries.len());
        for e in &entries {
            let row = match self.view {
                View::Manage => {
                    let pid = e.pid.unwrap_or(0);
                    let details = self.table.as_ref().and_then(|t| t.details(pid));
                    let count = self.entries.iter().filter(|x| x.pid == Some(pid)).count();
                    Row::new(vec![
                        pid.to_string(),
                        e.process_name.clone().unwrap_or_else(|| "?".into()),
                        count.to_string(),
                        details
                            .as_ref()
                            .and_then(|d| d.user.clone())
                            .unwrap_or_else(|| "-".into()),
                        details
                            .as_ref()
                            .and_then(|d| d.exe.clone())
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "-".into()),
                    ])
                }
                _ => Row::new(vec![
                    e.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                    e.process_name.clone().unwrap_or_else(|| "-".into()),
                    e.local_port.to_string(),
                    e.local_addr.to_string(),
                    e.remote_port
                        .map(|p| p.to_string())
                        .unwrap_or_else(|| "-".into()),
                    e.remote_addr
                        .map(|a| a.to_string())
                        .unwrap_or_else(|| "-".into()),
                    e.protocol.as_str().to_uppercase(),
                    e.state.as_str().to_string(),
                    e.user.clone().unwrap_or_else(|| "-".into()),
                ]),
            };
            rows.push(row);
        }
        let table = Table::new(rows, widths)
            .header(header)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray))
                    .title(format!(" {} • {} rows ", self.view.title(), entries.len())),
            )
            .row_highlight_style(Style::default().bg(Color::Rgb(20, 40, 50)).fg(Color::White))
            .highlight_symbol("▶ ");
        let mut state = self.table_state;
        state.select(Some(self.selected));
        f.render_stateful_widget(table, area, &mut state);
    }

    fn render_footer(&self, f: &mut ratatui::Frame, area: Rect) {
        let hints = match self.view {
            View::Manage => " Enter:inspect  k:terminate  /:search  s:sort  d:dir  Tab:view  r:refresh  ?:help  q:quit ",
            _ => " Enter:inspect  k:terminate  /:search  p:port  s:sort  d:dir  Tab:view  r:refresh  ?:help  q:quit ",
        };
        let mut spans: Vec<Span> = Vec::new();
        // Transient status messages (search applied, terminated, errors)
        // are shown here so user actions always have visible feedback.
        if let Some((msg, at)) = &self.status {
            if at.elapsed() < Duration::from_secs(8) {
                spans.push(Span::styled(
                    format!(" {msg}  "),
                    Style::default().fg(ACCENT),
                ));
            }
        }
        spans.push(Span::styled(hints, Style::default().fg(DIM)));
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }

    fn centered_dialog(&self, percent_x: u16, percent_y: u16, area: Rect) -> Rect {
        centered_rect(percent_x, percent_y, area)
    }

    fn render_inspector(&self, f: &mut ratatui::Frame, area: Rect, pid: u32) {
        let details = self.table.as_ref().and_then(|t| t.details(pid));
        let sockets: Vec<SocketEntry> = self
            .entries
            .iter()
            .filter(|e| e.pid == Some(pid))
            .cloned()
            .collect();
        let info = ProcessInfo {
            pid,
            ppid: details.as_ref().map(|d| d.ppid).unwrap_or(0),
            name: details
                .as_ref()
                .map(|d| d.name.clone())
                .unwrap_or_else(|| "?".into()),
            exe: details.as_ref().and_then(|d| d.exe.clone()),
            cmdline: details
                .as_ref()
                .map(|d| d.cmdline.clone())
                .unwrap_or_default(),
            user: details.as_ref().and_then(|d| d.user.clone()),
            status: details
                .as_ref()
                .map(|d| d.status.clone())
                .unwrap_or_default(),
            start_time: details.as_ref().map(|d| d.start_time).unwrap_or(0),
            memory_bytes: details.as_ref().map(|d| d.memory_bytes).unwrap_or(0),
            sockets,
        };
        let text = crate::output::format_process(&info);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN))
            .title(format!(" Process {pid} "));
        let inner = block.inner(self.centered_dialog(70, 80, area));
        f.render_widget(Clear, self.centered_dialog(70, 80, area));
        f.render_widget(block, self.centered_dialog(70, 80, area));
        f.render_widget(
            Paragraph::new(text)
                .wrap(Wrap { trim: false })
                .scroll((0, 0)),
            inner,
        );
    }

    fn render_kill_confirm(&self, f: &mut ratatui::Frame, area: Rect, details: &ProcessDetails) {
        let text = format!(
            "Terminate process?\n\n{}\n\nThis sends SIGTERM (graceful).\n\n[y] confirm   [n/Esc] cancel",
            management::describe_target(details)
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Rgb(220, 80, 80)))
            .title(" Confirm termination ");
        let rect = self.centered_dialog(50, 40, area);
        f.render_widget(Clear, rect);
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        f.render_widget(Paragraph::new(text), inner);
    }

    fn render_help(&self, f: &mut ratatui::Frame, area: Rect) {
        let text = "\
PortNet keys
─────────────
q / Q        quit
Ctrl+C       quit (works in any dialog or prompt)
r / R        refresh now
/            search filter
Enter        inspect selected socket/process
k / K        terminate selected process (asks confirmation)
p / P        inspect a port
s / S        next / previous sort column
d / D        toggle sort direction
1 / 2 / 3    dashboard / connections / processes view
Tab          next view (Shift-Tab: previous)
Esc          clear filters / close dialog / cancel prompt
?            this help

Filters: protocol, state, port, pid — set via CLI or search.
All destructive actions require explicit confirmation.
Auto-refresh runs every cfg.refresh_interval_ms (default 2000 ms).
";
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN))
            .title(" Help ");
        let rect = self.centered_dialog(60, 70, area);
        f.render_widget(Clear, rect);
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        f.render_widget(Paragraph::new(text), inner);
    }

    fn render_settings(&self, f: &mut ratatui::Frame, area: Rect) {
        let cur = self.settings_field;
        let marker = |i: usize| if i == cur { "▶" } else { " " };
        let text = format!(
            "{} refresh interval: {} ms\n\
             {} sort column: {}\n\
             {} sort descending: {}\n\
             {} compact header: {}\n\
             {} show help bar: {}\n\n\
             ↑/↓ select · Enter/Space toggle · Esc save & close",
            marker(0),
            self.cfg.refresh_interval_ms,
            marker(1),
            self.cfg.sort_column.label(),
            marker(2),
            self.cfg.sort_descending,
            marker(3),
            self.cfg.compact_header,
            marker(4),
            self.cfg.show_help_bar,
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN))
            .title(" Settings ");
        let rect = self.centered_dialog(50, 50, area);
        f.render_widget(Clear, rect);
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        f.render_widget(Paragraph::new(text), inner);
    }

    fn render_prompt(
        &self,
        f: &mut ratatui::Frame,
        area: Rect,
        label: &str,
        buf: &str,
        hint: &str,
    ) {
        let text = format!("{label}> {buf}▌\n\n{hint}");
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN))
            .title(format!(" {label} "));
        let rect = centered_rect(50, 20, area);
        f.render_widget(Clear, rect);
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        f.render_widget(
            Paragraph::new(text).style(Style::default().fg(Color::White)),
            inner,
        );
        // Hint line in dim style.
        let hint_area = Rect {
            y: inner.y + 2,
            height: 1,
            ..inner
        };
        f.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(DIM))),
            hint_area,
        );
    }

    fn render_port_view(
        &self,
        f: &mut ratatui::Frame,
        area: Rect,
        port: u16,
        entries: &[SocketEntry],
    ) {
        let mut rows = Vec::new();
        for e in entries {
            rows.push(Row::new(vec![
                e.pid.map(|p| p.to_string()).unwrap_or_else(|| "?".into()),
                e.process_name.clone().unwrap_or_else(|| "-".into()),
                e.local_endpoint(),
                e.remote_endpoint(),
                e.protocol.as_str().to_uppercase(),
                e.state.as_str().to_string(),
            ]));
        }
        let table = Table::new(
            rows,
            [
                Constraint::Length(8),
                Constraint::Length(20),
                Constraint::Length(22),
                Constraint::Length(22),
                Constraint::Length(6),
                Constraint::Length(13),
            ],
        )
        .header(
            Row::new(vec!["PID", "PROCESS", "LOCAL", "REMOTE", "PROTO", "STATE"])
                .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)),
        )
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(CYAN))
                .title(format!(
                    " Port {port} — {} sockets — Esc close ",
                    entries.len()
                )),
        );
        let rect = self.centered_dialog(80, 70, area);
        f.render_widget(Clear, rect);
        f.render_widget(table, rect);
    }

    fn render_quit(&self, f: &mut ratatui::Frame, area: Rect) {
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(CYAN))
            .title(" Quit? ");
        let rect = centered_rect(40, 20, area);
        f.render_widget(Clear, rect);
        let inner = block.inner(rect);
        f.render_widget(block, rect);
        f.render_widget(
            Paragraph::new("Press y to quit, any other key to stay."),
            inner,
        );
    }
}

fn next_sort(col: SortColumn) -> SortColumn {
    let all = SortColumn::ALL;
    let i = all.iter().position(|c| *c == col).unwrap_or(0);
    all[(i + 1) % all.len()]
}

fn prev_sort(col: SortColumn) -> SortColumn {
    let all = SortColumn::ALL;
    let i = all.iter().position(|c| *c == col).unwrap_or(0);
    let n = all.len();
    all[(i + n - 1) % n]
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

fn spawn_discovery(tx: std::sync::mpsc::Sender<WorkerMsg>) {
    std::thread::spawn(move || match discovery::discover_full() {
        Ok(d) => {
            let _ = tx.send(WorkerMsg::Discovery(Box::new(d)));
        }
        Err(e) => {
            let _ = tx.send(WorkerMsg::Error(e.to_string()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ConnectionState, Protocol};
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn sample_entry(pid: u32, port: u16, name: &str) -> SocketEntry {
        SocketEntry {
            protocol: Protocol::Tcp,
            local_addr: "127.0.0.1".parse().unwrap(),
            local_port: port,
            remote_addr: Some("10.0.0.2".parse().unwrap()),
            remote_port: Some(443),
            state: ConnectionState::Established,
            pid: Some(pid),
            process_name: Some(name.into()),
            exe: None,
            user: Some("tester".into()),
            owner_unavailable: false,
        }
    }

    #[test]
    fn sorting_and_filtering() {
        let mut app = App::new(Config::default());
        app.entries = vec![
            sample_entry(10, 80, "httpd"),
            sample_entry(20, 443, "nginx"),
            sample_entry(30, 53, "dns"),
        ];
        app.filter.protocol = Some(Protocol::Tcp);
        app.filter.search = Some("nginx".into());
        let view = app.view_entries();
        assert_eq!(view.len(), 1);
        assert_eq!(view[0].process_name.as_deref(), Some("nginx"));

        app.filter.search = None;
        app.filter.protocol = None;
        app.sort = SortColumn::LocalPort;
        app.sort_desc = true;
        let view = app.view_entries();
        assert_eq!(view[0].local_port, 443);
    }

    #[test]
    fn renders_without_panic() {
        let mut app = App::new(Config::default());
        app.entries = vec![sample_entry(1, 22, "sshd")];
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal
            .draw(|f| app.render(f))
            .expect("render should succeed");
    }

    #[test]
    fn key_quit() {
        let mut app = App::new(Config::default());
        app.handle_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE));
        assert!(app.quit);
    }

    #[test]
    fn ctrl_c_quits_from_anywhere() {
        // Main view.
        let mut app = App::new(Config::default());
        app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.quit);

        // Inside the search prompt (previously 'c' was typed into the buffer).
        let mut app = App::new(Config::default());
        app.dialog = Dialog::SearchPrompt;
        app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.quit);
        assert!(app.search_buf.is_empty());
    }

    #[test]
    fn lowercase_k_is_terminate_not_navigation() {
        let mut app = App::new(Config::default());
        app.entries = vec![sample_entry(1, 22, "ssh"), sample_entry(2, 80, "http")];
        app.selected = 1;
        // Without a process table the confirm dialog cannot open, but 'k'
        // must NOT move the selection (the old vim-nav binding did).
        app.handle_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::NONE));
        assert_eq!(app.selected, 1);
    }

    #[test]
    fn search_prompt_esc_cancels_without_applying() {
        let mut app = App::new(Config::default());
        app.dialog = Dialog::SearchPrompt;
        app.handle_key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE));
        app.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::NONE));
        assert_eq!(app.search_buf, "ab");
        app.handle_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(matches!(app.dialog, Dialog::None));
        assert!(app.search_buf.is_empty());
        assert!(app.filter.search.is_none());
    }

    #[test]
    fn search_prompt_enter_applies_filter() {
        let mut app = App::new(Config::default());
        app.dialog = Dialog::SearchPrompt;
        for c in "nginx".chars() {
            app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
        app.handle_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(matches!(app.dialog, Dialog::None));
        assert_eq!(app.filter.search.as_deref(), Some("nginx"));
    }

    #[test]
    fn prompts_ignore_modified_chars() {
        let mut app = App::new(Config::default());
        app.dialog = Dialog::SearchPrompt;
        app.handle_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::CONTROL));
        app.handle_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::ALT));
        assert!(app.search_buf.is_empty());
    }
}
