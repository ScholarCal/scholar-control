//! Shared home for the ScholarCal public API client, models, and scheduling rules.
pub mod proposal;

mod booking;
mod demo;
mod free;
pub use free::{Free, Slot};
mod live;
mod session;

pub use booking::{Agenda, AuditLog, Observer};
pub use demo::DemoCalendar;
pub use live::{
    Action, Assistant, CalendarInfo, CalendarList, LiveCalendar, Note, ScheduleReview, Undo,
};
pub use session::{Access, Session};

use chrono::{DateTime, Local};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt};
use uuid::Uuid;

pub type Moment = DateTime<Local>;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, PartialEq)]
pub enum Error {
    Disconnected,
    InvalidKey,
    WriteDenied,
    Keychain,
    MissingScope(&'static str),
    Conflict(Vec<Event>),
    /// An earlier attempt with this request is still running. Retry it unchanged.
    InProgress,
    /// The request already completed and its event was deleted since.
    EventGone,
    RateLimited,
    Allowance(&'static str, Option<Moment>),
    Action(&'static str),
    PartialUndo(Vec<String>, Vec<String>),
    Http(u16),
    Network,
    BadResponse,
    InvalidEvent,
    DemoUsage,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Disconnected => "Not connected to ScholarCal.",
            Self::InvalidKey => "Invalid or expired ScholarCal API key.",
            Self::WriteDenied => "Invalid key or missing agent:write scope.",
            Self::Keychain => "Could not access the system keychain.",
            Self::MissingScope(scope) => return write!(f, "Required scope: {scope}"),
            Self::Conflict(_) => "That time overlaps an event already on the calendar.",
            Self::InProgress => "That booking is still being processed. Try again in a moment.",
            Self::EventGone => {
                "That booking already went through, but the event was deleted since."
            }
            Self::Action(message) => message,
            Self::Allowance(kind, reset) => {
                return match reset {
                    Some(at) => {
                        write!(f, "{kind} exhausted. Resets at {}.", at.format("%F %T %:z"))
                    }
                    None => write!(f, "{kind} exhausted. No reset time supplied by ScholarCal."),
                };
            }
            Self::PartialUndo(done, failed) => {
                return write!(
                    f,
                    "Partial undo. Canceled [{}]. Failed [{}].",
                    done.join(", "),
                    failed.join(", ")
                );
            }
            Self::RateLimited => "ScholarCal rate limit reached. Try again later.",
            Self::Http(code) => return write!(f, "ScholarCal returned HTTP {code}"),
            Self::Network => "Could not reach ScholarCal.",
            Self::BadResponse => "Invalid ScholarCal response.",
            Self::InvalidEvent => "Check the title and time range.",
            Self::DemoUsage => "Usage is unavailable in demo mode.",
        })
    }
}
impl std::error::Error for Error {}

fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Event {
    pub id: String,
    pub calendar_id: Option<String>,
    #[serde(default = "untitled", deserialize_with = "title")]
    pub title: String,
    #[serde(rename = "start_time")]
    pub start: Moment,
    #[serde(rename = "end_time")]
    pub end: Moment,
}

fn untitled() -> String {
    "(untitled)".into()
}
fn title<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?
        .filter(|s| !s.is_empty())
        .unwrap_or_else(untitled))
}

impl Event {
    pub fn duration_minutes(&self) -> i64 {
        (self.end - self.start).num_minutes()
    }
}
impl fmt::Display for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] {} - {}  ({} min)  {}",
            clean(&self.id),
            self.start.format("%a %b %d  %I:%M %p"),
            self.end.format("%I:%M %p"),
            self.duration_minutes(),
            clean(&self.title)
        )
    }
}

/// One booking intent. Reuse this value for retries, including explicit force.
#[derive(Debug, Clone)]
pub struct EventRequest {
    title: String,
    start: Moment,
    end: Moment,
    location: Option<String>,
    idempotency_key: Uuid,
}
impl fmt::Display for EventRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} to {}  {}",
            self.start.format("%F %R %:z"),
            self.end.format("%F %R %:z"),
            clean(&self.title)
        )?;
        if let Some(location) = &self.location {
            write!(f, " at {}", clean(location))?;
        }
        Ok(())
    }
}

impl EventRequest {
    pub fn new(
        title: String,
        start: Moment,
        end: Moment,
        location: Option<String>,
    ) -> Result<Self> {
        if title.trim().is_empty() || title.chars().count() > 255 || end <= start {
            return Err(Error::InvalidEvent);
        }
        Ok(Self {
            title,
            start,
            end,
            location: location.filter(|s| !s.is_empty()),
            idempotency_key: Uuid::new_v4(),
        })
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Window {
    pub events: Vec<Event>,
    pub truncated: bool,
    pub connected_partial: bool,
}

#[derive(Debug, Deserialize)]
pub struct Usage {
    pub tier: Tier,
    pub week: Week,
    pub allowances: Vec<Allowance>,
    pub capabilities: BTreeMap<String, bool>,
    pub upgrade: Option<Upgrade>,
    pub plans: Vec<Plan>,
}
#[derive(Debug, Deserialize)]
pub struct Tier {
    pub key: String,
    pub name: String,
    pub plan: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct Week {
    pub start: Moment,
    pub reset_at: Moment,
    pub resets: String,
}
#[derive(Debug, Deserialize)]
pub struct Allowance {
    pub feature: String,
    pub label: Option<String>,
    pub period: String,
    pub limit: Option<i64>,
    pub used: i64,
    pub remaining: Option<i64>,
    pub unlimited: bool,
    pub reset_at: Option<Moment>,
    pub daily_limit: Option<i64>,
    pub daily_used: Option<i64>,
}
#[derive(Debug, Deserialize)]
pub struct Upgrade {
    pub recommended_plan: Option<String>,
    pub recommended_plan_name: Option<String>,
    pub upgrade_url: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct Plan {
    pub key: String,
    pub name: String,
    pub monthly_price_usd: Option<f64>,
    pub annual_price_usd: Option<f64>,
    pub weekly: BTreeMap<String, Option<i64>>,
    pub knowledge_search: Option<bool>,
    pub booking_branding: Option<bool>,
}

pub trait Calendar {
    fn list_events(&self, start: Moment, end: Moment) -> Result<Window>;
    /// Calendar views supplement personal events with selected calendar availability.
    /// Keep list_events unchanged for the one-line commands.
    fn agenda_events(&self, start: Moment, end: Moment) -> Result<Window> {
        self.list_events(start, end)
    }
    fn availability(&self, start: Moment, end: Moment) -> Result<Window>;
    fn create_event(&mut self, request: &EventRequest, force: bool) -> Result<Event>;
    fn usage(&self) -> Result<Usage>;
}
