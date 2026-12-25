use super::{
    brand, demo_lanes,
    hub::*,
    lanes::*,
    palette::{self, Action},
    state::{Job, Page, State},
    theme::*,
};
use chrono::NaiveDate;
use crossterm::event::{KeyCode::*, KeyEvent, KeyEventKind, KeyModifiers};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum View {
    Home,
    Calendar,
    Lanes,
    Inbox,
    Machines,
    Contacts,
    Settings,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pane {
    Main,
    Nav,
    Side,
}
#[derive(PartialEq, Debug)]
pub enum Dialog {
    None,
    Search,
    Help,
    Jump,
    Reason,
    Confirm,
}
pub struct Shell {
    pub agents: super::agents::Directory,
    pub demo: bool,
    pub models: Vec<String>,
    pub contacts: Vec<String>,
    pub theme: Theme,
    pub calendar: State,
    pub view: View,
    pub pane: Pane,
    pub dialog: Dialog,
    pub chats: Vec<super::chat::Chat>,
    pub overlap: bool,
    pub send: Option<std::sync::mpsc::SyncSender<super::workers::Work>>,
    pub drafts: Vec<String>,
    pub tab: usize,
    pub nav: usize,
    pub selected: usize,
    pub result: usize,
    pub scroll: u16,
    pub side: usize,
    pub input: String,
    pub message: String,
    pub readonly: bool,
    pub quit: bool,
    pub frame: usize,
    pub board: Board,
    pub device_names: std::collections::HashMap<String, String>,
    pub inbox: usize,
    pub setup: Option<(Step, String)>,
    pub error: Option<&'static str>,
    pub busy: bool,
    pub request: Option<Request>,
    pub review: Option<Request>,
    pub activity: Vec<String>,
}
impl Shell {
    pub fn new(demo: bool, theme: Theme, date: NaiveDate, motion: bool) -> Self {
        let names = |var: &str| {
            std::env::var(var)
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty() && n.len() <= 80 && !n.chars().any(char::is_control))
                .take(100)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        Self {
            agents: Default::default(),
            models: if demo {
                vec![]
            } else {
                names("SCHOLAR_HERMES_MODELS")
            },
            contacts: if demo {
                vec!["Alex".into()]
            } else {
                names("SCHOLAR_CONTACTS")
            },
            demo,
            theme,
            calendar: State::new(date),
            view: View::Home,
            pane: Pane::Main,
            dialog: Dialog::None,
            chats: vec![Default::default()],
            overlap: false,
            send: None,
            drafts: vec![String::new()],
            tab: 0,
            nav: 0,
            selected: 0,
            result: 0,
            scroll: 0,
            side: 0,
            input: String::new(),
            message: String::new(),
            readonly: true,
            quit: false,
            frame: if motion && !theme.ascii() {
                0
            } else {
                brand::STILL
            },
            device_names: Default::default(),
            inbox: 0,
            board: if demo {
                demo_lanes::sample()
            } else {
                Board::default()
            },
            setup: None,
            error: None,
            busy: false,
            request: None,
            review: None,
            activity: vec![],
        }
    }
    pub fn visible(&self, wide: bool) -> bool {
        wide || self.pane == Pane::Side || matches!(self.view, View::Lanes | View::Inbox)
    }
    pub fn refresh(&mut self) {
        if !self.demo && !self.busy && self.request.is_none() && self.dialog == Dialog::None {
            self.request = Some(Request::Read)
        }
    }
    pub fn finish(&mut self, op: Request, reply: Check<Hub>) {
        self.busy = false;
        match reply {
            Err(e) => {
                self.error = Some(e);
                self.setup = None;
                if !matches!(op, Request::Read) {
                    self.message = "Change unverified. Refresh before retrying.".into();
                }
            }
            Ok(Hub::Missing(step, cwd)) => {
                self.error = None;
                self.selected = 0;
                self.setup = Some((step, cwd));
                self.board = Board::default();
            }
            Ok(Hub::Ready(board)) => {
                if let Some(prev) = self.board.lanes.get(self.selected) {
                    self.selected = board
                        .lanes
                        .iter()
                        .position(|l| l.name == prev.name)
                        .unwrap_or(0);
                }
                self.error = None;
                self.setup = None;
                self.board = board;
                if let Request::Toggle(old, reason) = op {
                    if self
                        .board
                        .lanes
                        .iter()
                        .any(|l| l.name == old.name && l.disabled != old.disabled)
                    {
                        self.activity.push(format!(
                            "{} {}: {}",
                            if old.disabled { "Enabled" } else { "Disabled" },
                            old.name,
                            reason
                        ));
                        self.message = self.activity.last().unwrap().clone()
                    } else {
                        self.message = "Change not verified. Refresh.".into()
                    }
                }
            }
        }
    }
    pub fn open(&mut self, v: View) {
        self.view = v;
        if matches!(v, View::Machines | View::Contacts) {
            self.load_agents();
        }
        self.pane = Pane::Main;
        if matches!(v, View::Lanes | View::Inbox) {
            self.refresh()
        }
    }
    fn action(&mut self, a: Action, wide: bool) {
        self.dialog = Dialog::None;
        self.message.clear();
        match a {
            Action::Newline => {
                self.open(View::Home);
                self.paste("\n")
            }
            Action::Command(cmd) => {
                if self.chats[self.tab].agent.is_some() {
                    self.new_draft(String::new());
                }
                self.open(View::Home);
                self.paste(cmd)
            }
            Action::New => self.new_draft(String::new()),
            Action::Tab(i) => {
                self.tab = i;
                self.chats[i].unread = 0;
                self.open(View::Home)
            }
            Action::Menu => {
                self.pane = if self.pane == Pane::Nav {
                    Pane::Main
                } else {
                    Pane::Nav
                }
            }
            Action::Inspector => {
                self.pane = if self.pane == Pane::Side {
                    Pane::Main
                } else {
                    Pane::Side
                };
                if self.pane == Pane::Side {
                    self.refresh()
                }
            }
            Action::Cycle => {
                self.pane = match self.pane {
                    Pane::Main if wide => Pane::Side,
                    Pane::Side if wide => Pane::Nav,
                    _ => Pane::Main,
                }
            }
            Action::Help => self.dialog = Dialog::Help,
            Action::Jump => self.dialog = Dialog::Jump,
            Action::Search => {
                self.dialog = Dialog::Search;
                self.input.clear();
                self.result = 0
            }
            Action::Lanes => self.open(View::Lanes),
            Action::Calendar => self.open(View::Calendar),
            Action::Machines => self.open(View::Machines),
            Action::Contacts => self.open(View::Contacts),
            Action::Inbox => self.open(View::Inbox),
            Action::Settings => self.open(View::Settings),
            Action::Theme => self.theme.day = !self.theme.day,
            Action::Refresh => self.refresh(),
            Action::Quit => self.quit = true,
            Action::Lane(i) => {
                self.selected = i;
                self.open(View::Lanes)
            }
        }
    }
    pub(super) fn review(&mut self) {
        self.scroll = 0;
        if self.busy || self.request.is_some() {
            self.message = "Refreshing. Try again shortly.".into();
            return;
        }
        if self.error.is_some() {
            self.refresh();
            return;
        }
        if self.board.lanes.is_empty() && self.setup.is_none() {
            self.refresh();
            return;
        }
        if self.readonly {
            self.message = "Read only. Open Settings to allow changes.".into();
            return;
        }
        self.input.clear();
        if let Some((step, _)) = self.setup {
            self.review = Some(Request::Setup(step));
            self.scroll = 0;
            self.dialog = Dialog::Confirm
        } else if let Some(l) = self.board.lanes.get(self.selected) {
            self.review = Some(Request::Toggle(Box::new(l.clone()), String::new()));
            self.dialog = Dialog::Reason
        }
    }
    fn apply(&mut self) {
        self.dialog = Dialog::None;
        let Some(mut op) = self.review.take() else {
            return;
        };
        if self.readonly {
            return;
        }
        if let Request::Toggle(_, reason) = &mut op {
            *reason = self.input.trim().into();
            if reason.is_empty() {
                return;
            }
        }
        if self.demo {
            if let Request::Toggle(_, reason) = &op {
                let mut board = self.board.clone();
                let l = &mut board.lanes[self.selected];
                l.disabled = !l.disabled;
                l.reason = if l.disabled {
                    reason.clone()
                } else {
                    String::new()
                };
                self.finish(op, Ok(Hub::Ready(board)))
            }
        } else {
            self.request = Some(op)
        }
    }
    pub fn key(&mut self, event: KeyEvent, wide: bool, small: bool) {
        if event.kind != KeyEventKind::Press {
            return;
        }
        let k = event.code;
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(k, Char('c' | 'C')) || small && k == Char('q') {
            self.quit = true;
            return;
        }
        if small {
            return;
        }
        if !wide || !matches!(k, F(2) | F(3) | F(6) | Up | Down | Tab | BackTab | Esc) {
            self.frame = brand::STILL;
        }
        self.message.clear();
        let prev = matches!(k, Up | BackTab);
        let step = |i: usize, n: usize| {
            if n == 0 {
                0
            } else {
                (i + if prev { n - 1 } else { 1 }) % n
            }
        };
        if let Some(action) = self.shortcut(event) {
            self.action(action, wide);
            return;
        }
        if self.dialog != Dialog::None {
            match k {
                _ if self.dialog == Dialog::Help => {
                    if matches!(k, Esc | F(1) | Char('?') | Enter) {
                        self.dialog = Dialog::None;
                    }
                }
                _ if self.dialog == Dialog::Jump => {
                    self.dialog = Dialog::None;
                    if let Char(digit @ '1'..='9') = k {
                        let i = digit as usize - '1' as usize;
                        if i < self.chats.len() {
                            self.action(Action::Tab(i), wide);
                        } else {
                            self.message = format!("Chat {digit} isn't open.");
                        }
                    }
                }
                Up | PageUp if self.dialog != Dialog::Search => {
                    self.scroll = self.scroll.saturating_sub(1)
                }
                Down | PageDown if self.dialog != Dialog::Search => {
                    self.scroll = self.scroll.saturating_add(1)
                }
                Esc => {
                    self.dialog = Dialog::None;
                    self.review = None;
                }
                Char('y' | 'Y') if self.dialog == Dialog::Confirm => self.apply(),
                Char('n') if self.dialog == Dialog::Confirm => {
                    self.dialog = Dialog::None;
                    self.review = None
                }
                _ if self.dialog == Dialog::Confirm => {}
                Enter if self.dialog == Dialog::Reason => {
                    if !self.input.trim().is_empty() {
                        self.scroll = 0;
                        self.dialog = Dialog::Confirm
                    }
                }
                Enter => {
                    if let Some(a) = palette::results(self).get(self.result) {
                        self.action(*a, wide)
                    }
                }
                Up | Down | Tab | BackTab if self.dialog == Dialog::Search => {
                    self.result = step(self.result, palette::results(self).len())
                }
                Backspace => {
                    self.input.pop();
                    self.result = 0
                }
                Char(c) if !ctrl && !c.is_control() && self.input.len() < 256 => {
                    self.input.push(c);
                    self.result = 0
                }
                _ => {}
            }
            return;
        }
        match k {
            Esc if self.pane != Pane::Main => self.pane = Pane::Main,
            Char('q') if self.pane != Pane::Main => self.quit = true,
            _ if self.pane == Pane::Nav => {
                let items = palette::menu(self);
                match k {
                    Up | Down | Tab | BackTab => self.nav = step(self.nav, items.len()),
                    Enter => self.action(items[self.nav], wide),
                    _ => {}
                }
            }
            _ if self.pane == Pane::Side => match k {
                Up | BackTab => self.side = self.side.saturating_sub(1),
                Down | Tab => self.side += 1,
                Enter => self.open(View::Lanes),
                Char('r') => self.refresh(),
                _ => {}
            },
            _ if self.view == View::Calendar => {
                if k == Esc
                    && matches!(
                        self.calendar.page,
                        Page::Browse | Page::Loading | Page::Failed(_)
                    )
                    && matches!(self.calendar.job, Job::Load(_))
                {
                    self.open(View::Home)
                } else if self.readonly
                    && (k == Char('a') && matches!(self.calendar.page, Page::Browse)
                        || matches!(
                            self.calendar.page,
                            Page::Confirm | Page::Conflict(_) | Page::Failed(_)
                        ) && matches!(self.calendar.job, Job::Book(..))
                            && matches!(k, Char('y' | 'Y' | 'r')))
                {
                    self.message = "Read only. Open Settings to allow changes.".into()
                } else {
                    self.calendar.key(event);
                    if matches!(self.calendar.page, Page::Confirm)
                        && k == Enter
                        && let Job::Book(request, _) = self.calendar.job.clone()
                    {
                        self.calendar.page = Page::Browse;
                        self.calendar.job = Job::Load(self.calendar.first);
                        let c = &mut self.chats[self.tab];
                        if c.agent.is_some()
                            || c.pending.is_some()
                            || c.review.is_some()
                            || !c.held.is_empty()
                        {
                            self.action(Action::New, wide);
                        } else {
                            c.held = std::mem::take(&mut self.drafts[self.tab]);
                            self.open(View::Home);
                        }
                        self.drafts[self.tab] = request.draft();
                        self.chats[self.tab].cursor = self.drafts[self.tab].len();
                        self.submit(
                            super::workers::Op::Book((*request).clone(), Default::default()),
                            true,
                        )
                    }
                    self.quit = matches!(self.calendar.page, Page::Quit)
                }
            }
            Char('q')
                if self.view != View::Home
                    || self.drafts[self.tab].is_empty()
                        && self.chats[self.tab].review.is_none()
                        && self.chats[self.tab].prompt.is_none() =>
            {
                self.quit = true
            }
            _ if self.view == View::Home => self.compose(event),
            _ if matches!(self.view, View::Machines | View::Contacts) => self.agent_key(k),
            Esc => self.open(View::Home),
            Char('o') if self.view == View::Settings => self.overlap = !self.overlap,
            _ if self.view == View::Inbox => match k {
                Up | Down | Tab | BackTab => {
                    self.inbox = step(self.inbox, super::inbox::count(self))
                }
                Char('r') => self.refresh(),
                Enter => match super::inbox::selected(self) {
                    Some(super::inbox::Selection::Chat(i)) => self.action(Action::Tab(i), wide),
                    Some(super::inbox::Selection::Job(brief)) => {
                        self.action(Action::New, wide);
                        self.drafts[self.tab] = format!("Follow {} / {}", brief.repo, brief.key);
                        self.submit(super::workers::Op::Lane(brief), true);
                    }
                    None => {}
                },
                _ => {}
            },
            Enter if self.view == View::Settings && (!self.busy || self.readonly) => {
                self.readonly = !self.readonly
            }
            Char('t') if self.view == View::Settings => self.theme.day = !self.theme.day,
            _ if self.view == View::Lanes => match k {
                Up | Down | Tab | BackTab => {
                    self.selected = step(self.selected, self.board.lanes.len())
                }
                Char('r') => self.refresh(),
                Char('e') => {
                    if let Some(l) = self.board.lanes.get(self.selected) {
                        let name = l.name.clone();
                        if self.chats[self.tab].agent.is_some() {
                            self.new_draft(String::new());
                        }
                        self.chats[self.tab].target = name;
                        self.open(View::Home)
                    }
                }
                Enter => self.review(),
                _ => {}
            },
            _ => {}
        }
    }
}
