use super::*;
use chrono::{Days, TimeZone};
use std::{
    fs::OpenOptions,
    io::{self, Write},
    path::PathBuf,
    rc::Rc,
};

pub trait Observer {
    fn booked(&self, event: &Event) -> io::Result<()>;
}

pub struct AuditLog(pub PathBuf);
impl Observer for AuditLog {
    fn booked(&self, event: &Event) -> io::Result<()> {
        let mut options = OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.0)?;
        writeln!(
            file,
            "{}  event.booked  {}",
            Local::now().format("%Y-%m-%dT%H:%M:%S"),
            event
        )
    }
}

pub struct Agenda<C> {
    calendar: C,
    observers: Vec<Rc<dyn Observer>>,
    failures: usize,
}
impl<C: Calendar> Agenda<C> {
    pub fn new(calendar: C) -> Self {
        Self {
            calendar,
            observers: vec![],
            failures: 0,
        }
    }
    pub fn calendar(&self) -> &C {
        &self.calendar
    }
    pub fn subscribe(&mut self, observer: Rc<dyn Observer>) {
        if !self.observers.iter().any(|o| Rc::ptr_eq(o, &observer)) {
            self.observers.push(observer)
        }
    }
    pub fn unsubscribe(&mut self, observer: &Rc<dyn Observer>) {
        self.observers.retain(|o| !Rc::ptr_eq(o, observer));
    }
    /// Report failed observers separately so a log failure never prompts a rebooking.
    pub fn take_observer_failures(&mut self) -> usize {
        std::mem::take(&mut self.failures)
    }
    pub fn schedule(&mut self, request: &EventRequest, force: bool) -> Result<Event> {
        let event = self.calendar.create_event(request, force)?;
        let before = self.observers.len();
        self.observers.retain(|o| o.booked(&event).is_ok());
        self.failures += before - self.observers.len();
        Ok(event)
    }
    fn days(&self, count: u64) -> Result<Window> {
        let today = Local::now().date_naive();
        let midnight = |date: chrono::NaiveDate| {
            Local
                .from_local_datetime(&date.and_hms_opt(0, 0, 0).unwrap())
                .earliest()
                .ok_or(Error::InvalidEvent)
        };
        self.calendar
            .list_events(midnight(today)?, midnight(today + Days::new(count))?)
    }
    pub fn today(&self) -> Result<Window> {
        self.days(1)
    }
    pub fn next_seven_days(&self) -> Result<Window> {
        self.days(7)
    }
}
