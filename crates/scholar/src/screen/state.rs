use crate::args::{self, Command};
use chrono::{Days, NaiveDate};
use crossterm::event::{KeyCode as Key, KeyEvent, KeyEventKind, KeyModifiers};
use scholar_core::{Error, Event, EventRequest, Window};
use std::sync::Arc;

#[derive(Clone)]
pub enum Job {
    Load(NaiveDate),
    Book(Arc<EventRequest>, bool),
}

pub enum Reply {
    Week(Window),
    Booked(Event),
}

#[derive(Default)]
pub struct Form {
    pub fields: [String; 4],
    pub focus: usize,
    pub error: String,
}

impl Form {
    fn edit(&mut self, key: Key, date: NaiveDate) -> Option<Job> {
        let field = &mut self.fields[self.focus];
        match key {
            Key::Char(c) if !c.is_control() && field.chars().count() < 255 => field.push(c),
            Key::Backspace => {
                field.pop();
            }
            Key::Up | Key::BackTab => self.focus = (self.focus + 3) % 4,
            Key::Down | Key::Tab => self.focus = (self.focus + 1) % 4,
            Key::Enter => {
                let [title, time, minutes, location] = &self.fields;
                let duration = if minutes.is_empty() { "60" } else { minutes };
                if !matches!(duration.parse::<u32>(), Ok(1..)) {
                    self.error = "Enter a positive number of minutes.".into();
                    return None;
                }
                match args::parse(&[
                    "add",
                    title,
                    &date.to_string(),
                    time,
                    "--minutes",
                    duration,
                    "--location",
                    location,
                ]) {
                    Ok(Command::Add { request, .. }) => {
                        return Some(Job::Book(Arc::new(request), false));
                    }
                    Err(e) => self.error = e.render(false),
                    _ => unreachable!(),
                }
            }
            _ => {}
        }
        None
    }
}

pub enum Page {
    Loading,
    Browse,
    Detail,
    Edit(Form),
    Confirm,
    Conflict(Vec<Event>),
    Failed(Error),
    Quit,
}

pub struct State {
    pub first: NaiveDate,
    pub day: usize,
    pub selected: usize,
    pub window: Window,
    pub picker: super::picker::Picker,
    pub page: Page,
    pub job: Job,
    pub notice: String,
    pub scroll: u16,
}

impl State {
    pub fn new(first: NaiveDate) -> Self {
        Self {
            first,
            day: 0,
            selected: 0,
            window: Window::default(),
            picker: Default::default(),
            page: Page::Loading,
            job: Job::Load(first),
            notice: String::new(),
            scroll: 0,
        }
    }

    pub fn date(&self) -> NaiveDate {
        self.first + Days::new(self.day as u64)
    }

    pub fn visible_events(&self) -> impl Iterator<Item = &Event> {
        self.window.events.iter().filter(|e| self.picker.visible(e))
    }

    pub fn events(&self) -> impl Iterator<Item = &Event> {
        self.visible_events()
            .filter(|e| e.start.date_naive() == self.date())
    }

    // Only one job can be in flight. Keep its original request until success or cancellation.
    pub fn finish(&mut self, reply: scholar_core::Result<Reply>) {
        self.scroll = 0;
        self.page = match reply {
            Ok(Reply::Week(window)) => {
                self.window = window;
                self.selected = 0;
                Page::Browse
            }
            Ok(Reply::Booked(event)) => {
                self.notice = format!("Booked {}  {}", event.start.format("%R"), event.title);
                self.job = Job::Load(self.first);
                Page::Loading
            }
            Err(Error::Conflict(events)) if matches!(self.job, Job::Book(..)) => {
                Page::Conflict(events)
            }
            Err(e) => Page::Failed(e),
        }
    }

    fn cancel(&mut self) {
        self.job = Job::Load(self.first);
        self.page = Page::Browse;
        self.scroll = 0;
    }

    pub fn key(&mut self, event: KeyEvent) {
        if event.kind != KeyEventKind::Press {
            return;
        }
        let key = event.code;
        if event.modifiers.contains(KeyModifiers::CONTROL) {
            if matches!(key, Key::Char('c' | 'C')) {
                self.page = Page::Quit;
            }
            return;
        }
        if let Page::Edit(form) = &mut self.page {
            if key == Key::Esc {
                self.cancel();
            } else if let Some(job) = form.edit(key, self.first + Days::new(self.day as u64)) {
                self.job = job;
                self.page = Page::Confirm;
            }
            return;
        }
        if key == Key::Char('q') {
            self.page = Page::Quit;
            return;
        }
        match (&self.page, key) {
            (Page::Browse, Key::Left | Key::Right) => {
                self.day = (self.day + if key == Key::Left { 6 } else { 1 }) % 7;
                self.selected = 0;
                self.notice.clear();
            }
            (Page::Browse, Key::Up) => self.selected = self.selected.saturating_sub(1),
            (Page::Browse, Key::Down) if self.selected + 1 < self.events().count() => {
                self.selected += 1
            }
            (Page::Browse, Key::Enter) if self.events().next().is_some() => {
                self.page = Page::Detail
            }
            (Page::Browse, Key::Char('a')) => {
                self.notice.clear();
                self.page = Page::Edit(Form::default());
            }
            (Page::Browse | Page::Failed(_), Key::Char('r')) => self.page = Page::Loading,
            (Page::Confirm | Page::Conflict(_), Key::Char('y' | 'Y')) => {
                if let Job::Book(_, force) = &mut self.job {
                    *force = matches!(self.page, Page::Conflict(_));
                    self.page = Page::Loading;
                }
            }
            (Page::Detail | Page::Confirm | Page::Conflict(_), Key::Up) => {
                self.scroll = self.scroll.saturating_sub(1)
            }
            (Page::Detail | Page::Confirm | Page::Conflict(_), Key::Down) => {
                self.scroll = self.scroll.saturating_add(1)
            }
            (Page::Detail | Page::Confirm | Page::Conflict(_), Key::Esc | Key::Char('n')) => {
                self.cancel()
            }
            (Page::Failed(_), Key::Esc) if matches!(self.job, Job::Book(..)) => self.cancel(),
            _ => {}
        }
    }
}
