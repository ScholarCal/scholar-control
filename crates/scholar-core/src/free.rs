use super::*;
use chrono::{Days, Duration, TimeZone, Timelike};
use serde::Serialize;

#[derive(Deserialize, Default)]
pub(crate) struct Context {
    timezone: Option<chrono_tz::Tz>,
    working_hours: Option<Hours>,
}

#[derive(Deserialize)]
struct Hours {
    day_start_hour: u32,
    day_end_hour: u32,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Slot {
    pub start: Moment,
    pub end: Moment,
}

#[derive(Debug, Serialize)]
pub struct Free {
    pub slots: Vec<Slot>,
    pub truncated: bool,
    pub connected_partial: bool,
}

impl Context {
    pub(crate) fn gaps(&self, now: Moment, minutes: u32, busy: Window) -> Result<Free> {
        match self.timezone {
            Some(zone) => self.in_zone(zone, now, minutes, busy),
            None => self.in_zone(Local, now, minutes, busy),
        }
    }

    fn in_zone(
        &self,
        zone: impl TimeZone,
        now: Moment,
        minutes: u32,
        mut busy: Window,
    ) -> Result<Free> {
        let (open, close) = self
            .working_hours
            .as_ref()
            .map_or((9, 21), |h| (h.day_start_hour, h.day_end_hour));
        if open >= 24
            || close <= open
            || close > 30
            || close - open > 24
            || busy.events.iter().any(|e| e.end < e.start)
        {
            return Err(Error::BadResponse);
        }
        // Round up so the printed clock time is still actionable.
        let now = now + Duration::seconds(60 - i64::from(now.second()));
        let now = now.with_nanosecond(0).ok_or(Error::BadResponse)?;
        let today = now.with_timezone(&zone).date_naive();
        let mut slots = Vec::new();
        busy.events.sort_by_key(|e| e.start);
        let mut gap = |start, end| {
            if end - start >= Duration::minutes(minutes.into()) {
                slots.push(Slot { start, end });
            }
        };
        // Include the tail of yesterday's overnight shift. Use wall-clock
        // boundaries but compare durations in elapsed time across DST.
        for day in 0..=7 {
            let date = today - Days::new(1) + Days::new(day);
            let boundary = |hour: u32| {
                let wall = date.and_hms_opt(0, 0, 0).unwrap() + Duration::hours(hour.into());
                zone.from_local_datetime(&wall)
                    .single()
                    .map(|t| t.with_timezone(&Local))
                    .ok_or(Error::BadResponse)
            };
            let mut cursor = boundary(open)?.max(now);
            let end = boundary(close)?;
            for event in &busy.events {
                if event.start >= end {
                    break;
                }
                if event.end <= cursor || event.end == event.start {
                    continue;
                }
                gap(cursor, event.start);
                cursor = cursor.max(event.end);
            }
            gap(cursor, end);
        }
        Ok(Free {
            slots,
            truncated: busy.truncated,
            connected_partial: busy.connected_partial,
        })
    }
}

impl DemoCalendar {
    pub fn free(&self, minutes: u32) -> Result<Free> {
        let now = Local::now();
        Context::default().gaps(
            now,
            minutes,
            self.availability(now, now + Duration::days(9))?,
        )
    }
}
