//! A decision belongs to one exact overlap, never to an entire time range.
use super::*;
#[derive(Clone, Default)]
pub struct Proposal {
    pub clashes: Vec<(Event, &'static str)>,
    pub accepted: Vec<Event>,
    pub truncated: bool,
    pub partial: bool,
    pub force: bool,
}
impl Proposal {
    pub fn merge(&mut self, rows: Window, source: &'static str, request: &EventRequest) {
        self.truncated |= rows.truncated;
        self.partial |= rows.connected_partial;
        for e in rows.events {
            if e.start >= request.end || e.end <= request.start {
                continue;
            }
            if let Some(old) = self.clashes.iter_mut().find(|(v, _)| {
                v == &e
                    || (!e.id.is_empty() && v.id == e.id)
                    || ((v.id.is_empty() || e.id.is_empty())
                        && v.title == e.title
                        && v.start == e.start
                        && v.end == e.end)
            }) {
                if old.0 != e {
                    self.accepted.retain(|a| a != &old.0);
                    *old = (e, source);
                }
            } else {
                self.clashes.push((e, source))
            }
        }
    }
    pub fn ready(&self) -> bool {
        self.clashes.iter().all(|(e, _)| self.accepted.contains(e))
    }
}
impl EventRequest {
    pub fn interval(&self) -> (Moment, Moment) {
        (self.start, self.end)
    }
    pub fn draft(&self) -> String {
        format!(
            "/add {} {} {} {}{}",
            self.start.format("%F"),
            self.start.format("%R"),
            (self.end - self.start).num_minutes(),
            self.title,
            self.location
                .as_ref()
                .map(|l| format!(" | {l}"))
                .unwrap_or_default()
        )
    }
}
