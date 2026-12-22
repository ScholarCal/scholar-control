use scholar_core::{Error, Event, Window};
use serde_json::{Value, json};

pub struct Failure {
    pub code: u8,
    message: String,
    conflicts: Vec<Event>,
}

impl Failure {
    pub fn new(code: u8, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            conflicts: vec![],
        }
    }
    pub fn usage(message: &str) -> Self {
        Self::new(2, message)
    }
    pub fn render(&self, json: bool) -> String {
        if json {
            json!({"error": self.message,"code":self.code,"conflicts":events(&self.conflicts)})
                .to_string()
        } else {
            let mut lines = vec![self.message.clone()];
            lines.extend(self.conflicts.iter().map(ToString::to_string));
            lines.join("\n")
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        let code = match error {
            Error::InvalidEvent => 2,
            Error::WriteDenied
            | Error::InvalidKey
            | Error::Disconnected
            | Error::Keychain
            | Error::MissingScope(_) => 3,
            Error::Conflict(conflicts) => {
                return Self {
                    code: 4,
                    message: "Conflict. Not booked. Use --force to allow overlap.".into(),
                    conflicts,
                };
            }
            Error::InProgress => {
                return Self::new(
                    5,
                    "Booking still in progress. Check your calendar before submitting again.",
                );
            }
            Error::EventGone => 6,
            _ => 1,
        };
        Self::new(code, error.to_string())
    }
}

pub enum Output {
    Info(&'static str),
    Planning(crate::planning::Report),
    Login,
    List(Window, bool),
    Booked(Event, Vec<Event>),
}

fn event(e: &Event) -> Value {
    json!({"id":e.id,"title":e.title,"start":e.start,"end":e.end})
}
fn events(rows: &[Event]) -> Vec<Value> {
    rows.iter().map(event).collect()
}

impl Output {
    pub fn render(self, demo: bool, json: bool) -> String {
        if json {
            let value = match self {
                Self::Planning(report) => report.json(demo),
                Self::Info(text) => json!({"text": text}),
                Self::Login => json!({"demo": demo, "saved": !demo}),
                Self::List(window, next) => {
                    let mut value = json!({
                        "demo": demo,
                        "truncated": window.truncated,
                        "connected_partial": window.connected_partial
                    });
                    if next {
                        value["event"] = json!(window.events.first().map(event));
                    } else {
                        value["events"] = json!(events(&window.events));
                    }
                    value
                }
                Self::Booked(e, conflicts) => json!({
                    "demo": demo, "event": event(&e), "conflicts": events(&conflicts)
                }),
            };
            return value.to_string();
        }
        let prefix = if demo { "[demo] " } else { "" };
        match self {
            Self::Planning(report) => report.text(prefix),
            Self::Info(text) => text.into(),
            Self::Login if demo => "Demo mode. No key saved.".into(),
            Self::Login => "Connected. Key saved in the system keychain.".into(),
            Self::List(window, next) => {
                let mut lines = Vec::new();
                if next {
                    lines.push(match window.events.first() {
                        Some(e) => format!("{prefix}{} {}", e.start.format("%a %H:%M"), e.title),
                        None => format!("{prefix}No upcoming events in the next seven days."),
                    });
                } else if window.events.is_empty() {
                    lines.push(format!("{prefix}Nothing scheduled."));
                } else {
                    lines.extend(window.events.iter().map(|e| format!("{prefix}{e}")));
                }
                if window.truncated {
                    lines.push("Warning: event list cut short.".into());
                }
                if window.connected_partial {
                    lines.push("Warning: a connected calendar is missing.".into());
                }
                lines.join("\n")
            }
            Self::Booked(e, _) => format!("{prefix}Booked {e}"),
        }
    }
}
