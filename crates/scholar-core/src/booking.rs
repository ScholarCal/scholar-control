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
    announced: std::collections::HashSet<Uuid>,
}
impl<C: Calendar> Agenda<C> {
    pub fn new(calendar: C) -> Self {
        Self {
            calendar,
            observers: vec![],
            failures: 0,
            announced: Default::default(),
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
        if !self.announced.insert(request.idempotency_key) {
            return Ok(event);
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Timelike};
    use std::{cell::Cell, fs};

    #[test]
    fn preview_today_and_week() {
        let agenda = Agenda::new(DemoCalendar::new().unwrap());
        let today = agenda.today().unwrap().events;
        let week = agenda.next_seven_days().unwrap().events;
        assert_eq!(today, week[..2]);
        assert_eq!(week.len(), 6);
        let expected = [
            ("Feed the animals", 0, 17, 30),
            ("Study for CEN3062C", 0, 21, 90),
            ("Gym", 1, 7, 60),
            ("CEN3062C Lecture", 1, 14, 90),
            ("Feed the animals", 1, 17, 30),
            ("Advising meeting", 3, 10, 30),
        ];
        for (i, (event, (title, day, hour, duration))) in week.iter().zip(expected).enumerate() {
            assert_eq!(event.id, format!("event {}", i + 1));
            assert_eq!(event.title, title);
            assert_eq!(
                event.start.date_naive(),
                Local::now().date_naive() + Days::new(day)
            );
            assert_eq!(event.start.hour(), hour);
            assert_eq!(event.duration_minutes(), duration);
        }
        assert!(
            today[0]
                .to_string()
                .ends_with("05:00 PM - 05:30 PM  (30 min)  Feed the animals")
        );
        assert_eq!(agenda.calendar().usage().unwrap_err(), Error::DemoUsage);
    }

    #[test]
    fn boundaries_conflicts_force_and_reset() {
        let mut demo = DemoCalendar::new().unwrap();
        let first = Agenda::new(DemoCalendar::new().unwrap())
            .today()
            .unwrap()
            .events
            .remove(0);
        let inside = first.start + Duration::minutes(1);
        assert_eq!(
            demo.list_events(first.start, first.end).unwrap().events,
            std::slice::from_ref(&first)
        );
        assert!(
            demo.list_events(inside, first.end)
                .unwrap()
                .events
                .is_empty()
        );
        let r = EventRequest::new("Lab".into(), inside, first.end, None).unwrap();
        assert_eq!(
            demo.create_event(&r, false),
            Err(Error::Conflict(vec![first.clone()]))
        );
        let booked = demo.create_event(&r, true).unwrap();
        assert_eq!(booked.id, "event 7");
        assert_eq!(demo.create_event(&r, true).unwrap(), booked);
        let adjacent = EventRequest::new(
            "Break".into(),
            first.end,
            first.end + Duration::minutes(10),
            None,
        )
        .unwrap();
        assert_eq!(demo.create_event(&adjacent, false).unwrap().id, "event 8");
        assert_eq!(Agenda::new(demo).today().unwrap().events[1], booked);
        assert_eq!(
            Agenda::new(DemoCalendar::new().unwrap())
                .today()
                .unwrap()
                .events
                .len(),
            2
        );
        assert!(EventRequest::new(" ".into(), inside, first.end, None).is_err());
        assert!(EventRequest::new("Lab".into(), first.end, inside, None).is_err());
    }

    struct Failing(Cell<usize>);
    impl Observer for Failing {
        fn booked(&self, _: &Event) -> io::Result<()> {
            self.0.set(self.0.get() + 1);
            Err(io::Error::other("unavailable"))
        }
    }
    #[test]
    fn notify_once_append_and_drop_failed_observer() {
        let mut agenda = Agenda::new(DemoCalendar::new().unwrap());
        let path = std::env::temp_dir().join(format!("{}.log", Uuid::new_v4()));
        let log: Rc<dyn Observer> = Rc::new(AuditLog(path.clone()));
        let failing = Rc::new(Failing(Cell::new(0)));
        agenda.subscribe(failing.clone());
        agenda.subscribe(log.clone());
        agenda.subscribe(log.clone());
        let first = agenda.today().unwrap().events.remove(0);
        let make = || EventRequest::new("L\nab".into(), first.start, first.end, None).unwrap();
        assert!(agenda.schedule(&make(), false).is_err());
        assert!(!path.exists());
        let retry = make();
        agenda.schedule(&retry, true).unwrap();
        agenda.schedule(&retry, true).unwrap();
        agenda.schedule(&make(), true).unwrap();
        assert_eq!(failing.0.get(), 1);
        assert_eq!(agenda.take_observer_failures(), 1);
        assert_eq!(agenda.take_observer_failures(), 0);
        agenda.unsubscribe(&log);
        agenda.unsubscribe(&log);
        agenda.schedule(&make(), true).unwrap();
        let data = fs::read_to_string(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(data.lines().count(), 2);
        for line in data.lines() {
            assert!(line[19..].starts_with("  event.booked  [event "));
            assert!(line.ends_with("  Lab"));
        }
    }
}
