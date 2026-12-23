use super::*;
use crate::free::Context;

#[derive(Deserialize)]
struct Snapshot {
    data: Context,
}

#[derive(Deserialize)]
struct Availability {
    data: Vec<Busy>,
    #[serde(default)]
    truncated: bool,
    #[serde(default)]
    connected_partial: bool,
}

#[derive(Deserialize)]
struct Busy {
    #[serde(flatten)]
    event: Event,
    status: Option<String>,
}

impl LiveCalendar {
    pub fn free(&self, minutes: u32) -> Result<Free> {
        self.free_at(minutes, Local::now)
    }

    pub(super) fn free_at(&self, minutes: u32, clock: impl Fn() -> Moment) -> Result<Free> {
        let now = clock();
        let end = now + chrono::Duration::days(9);
        let context: Snapshot = self.send(
            self.client
                .get(format!("{}/context", self.base))
                .query(&[("start", utc(now)), ("end", utc(end))]),
            false,
        )?;
        // The route selects fully contained rows. Pad both ends to include
        // ongoing events and events continuing beyond the last working day.
        let pad = chrono::Duration::days(7);
        let busy = self.connected(now - pad, end + pad)?;
        context.data.gaps(clock(), minutes, busy)
    }
    pub fn connected(&self, start: Moment, end: Moment) -> Result<Window> {
        let rows: Availability = self.send(
            self.client
                .get(format!("{}/calendar/availability", self.base))
                .query(&[
                    ("start", utc(start)),
                    ("end", utc(end)),
                    ("include_connected", "true".into()),
                ]),
            false,
        )?;
        Ok(Window {
            events: rows
                .data
                .into_iter()
                .filter(|r| {
                    !matches!(
                        r.status.as_deref(),
                        Some("canceled" | "cancelled" | "completed")
                    )
                })
                .map(|r| r.event)
                .collect(),
            truncated: rows.truncated,
            connected_partial: rows.connected_partial,
        })
    }
}
