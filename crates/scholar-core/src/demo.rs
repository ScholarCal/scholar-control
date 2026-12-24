use super::*;
use chrono::{Days, TimeZone};

pub struct DemoCalendar {
    events: Vec<Event>,
    bookings: BTreeMap<Uuid, usize>,
}
impl DemoCalendar {
    pub fn calendars() -> Vec<CalendarInfo> {
        [
            ("personal", "Personal", "owner", "#60a5fa"),
            ("classes", "Class schedule", "viewer", "#34d399"),
            ("advising", "Advising", "editor", "#fbbf24"),
        ]
        .into_iter()
        .map(|(id, name, role, color)| CalendarInfo {
            id: id.into(),
            name: name.into(),
            role: Some(role.into()),
            color: Some(color.into()),
            affects_availability: None,
        })
        .collect()
    }

    pub fn new() -> Result<Self> {
        let today = Local::now().date_naive();
        let mut events = Vec::new();
        for (day, hour, minutes, name, calendar) in [
            (0, 17, 30, "Feed the animals", "personal"),
            (0, 21, 90, "Study for CEN3062C", "classes"),
            (1, 7, 60, "Gym", "personal"),
            (1, 14, 90, "CEN3062C Lecture", "classes"),
            (1, 17, 30, "Feed the animals", "personal"),
            (3, 10, 30, "Advising meeting", "advising"),
        ] {
            let date = today + Days::new(day);
            let start = Local
                .from_local_datetime(&date.and_hms_opt(hour, 0, 0).unwrap())
                .earliest()
                .ok_or(Error::InvalidEvent)?;
            events.push(Event {
                calendar_id: Some(calendar.into()),
                id: format!("event {}", events.len() + 1),
                title: name.into(),
                start,
                end: start + chrono::Duration::minutes(minutes),
            });
        }
        Ok(Self {
            events,
            bookings: BTreeMap::new(),
        })
    }
    fn select(&self, start: Moment, end: Moment, overlaps: bool) -> Result<Window> {
        if end <= start {
            return Err(Error::InvalidEvent);
        }
        let mut events: Vec<_> = self
            .events
            .iter()
            .filter(|e| {
                e.start < end
                    && if overlaps {
                        e.end > start
                    } else {
                        e.start >= start
                    }
            })
            .cloned()
            .collect();
        events.sort_by_key(|e| e.start);
        Ok(Window {
            events,
            ..Window::default()
        })
    }
}
impl Calendar for DemoCalendar {
    fn list_events(&self, start: Moment, end: Moment) -> Result<Window> {
        self.select(start, end, false)
    }
    fn availability(&self, start: Moment, end: Moment) -> Result<Window> {
        self.select(start, end, true)
    }
    fn create_event(&mut self, r: &EventRequest, force: bool) -> Result<Event> {
        if let Some(i) = self.bookings.get(&r.idempotency_key) {
            return Ok(self.events[*i].clone());
        }
        if !force {
            let conflicts = self.availability(r.start, r.end)?.events;
            if !conflicts.is_empty() {
                return Err(Error::Conflict(conflicts));
            }
        }
        let event = Event {
            calendar_id: Some("personal".into()),
            id: format!("event {}", self.events.len() + 1),
            title: clean(&r.title),
            start: r.start,
            end: r.end,
        };
        self.bookings.insert(r.idempotency_key, self.events.len());
        self.events.push(event.clone());
        Ok(event)
    }
    fn usage(&self) -> Result<Usage> {
        Err(Error::DemoUsage)
    }
}
