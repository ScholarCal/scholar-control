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
        let rows: Availability = self.send(
            self.client
                .get(format!("{}/calendar/availability", self.base))
                .query(&[
                    ("start", utc(now - pad)),
                    ("end", utc(end + pad)),
                    ("include_connected", "true".into()),
                ]),
            false,
        )?;
        context.data.gaps(
            clock(),
            minutes,
            Window {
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
            },
        )
    }
}
