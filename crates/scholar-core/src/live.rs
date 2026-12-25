mod actions;
mod free;
mod meetings;
mod messages;
use super::*;
pub use actions::{Action, Assistant, Note, ScheduleReview, Undo};
use chrono::{SecondsFormat, Utc};
pub use meetings::*;
pub use messages::*;
use reqwest::{
    blocking::{Client, RequestBuilder},
    header::AUTHORIZATION,
    redirect::Policy,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    time::Duration,
};

const API: &str = "https://scholarcal.com/api/public/v1";
const MAX_BODY: u64 = 8 * 1024 * 1024;

pub struct LiveCalendar {
    session: Session,
    client: Client,
    base: String,
}

#[derive(Deserialize)]
struct Rows {
    data: Vec<Event>,
    #[serde(default)]
    truncated: bool,
    #[serde(default)]
    connected_partial: bool,
}

#[derive(Deserialize)]
struct Created {
    data: Option<Event>,
}
#[derive(Deserialize)]
struct Conflict {
    conflicts: Vec<Event>,
}

#[derive(Serialize)]
struct Create<'a> {
    title: &'a str,
    start_time: String,
    end_time: String,
    force: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<&'a str>,
    idempotency_key: Uuid,
}
fn utc(moment: Moment) -> String {
    moment
        .with_timezone(&Utc)
        .to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

// Sanitize decoded JSON, including escaped controls and credentials echoed by the server.
fn sanitize(value: &mut Value, key: &str) {
    let scrub = |s: &str| {
        // Unicode formatting and line separators can reorder a review card.
        clean(s)
            .replace(['\u{061c}', '\u{200e}', '\u{200f}'], "")
            .replace(
                |c: char| matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'),
                "",
            )
            .replace(key, "[redacted]")
    };
    match value {
        Value::String(s) => *s = scrub(s),
        Value::Array(values) => values.iter_mut().for_each(|v| sanitize(v, key)),
        Value::Object(map) => {
            for (name, mut v) in std::mem::take(map) {
                sanitize(&mut v, key);
                map.insert(scrub(&name), v);
            }
        }
        _ => {}
    }
}
fn client_builder() -> reqwest::blocking::ClientBuilder {
    Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(15))
}

impl LiveCalendar {
    pub fn new(session: Session) -> Result<Self> {
        let client = client_builder()
            .https_only(true)
            .build()
            .map_err(|_| Error::Network)?;
        Ok(Self {
            session,
            client,
            base: API.into(),
        })
    }
    /// The device registry returns a bare devices object, without a success flag.
    pub fn device_names(&self) -> Result<HashMap<String, String>> {
        let (status, response) =
            self.request(self.client.get(format!("{}/devices", self.base)), false)?;
        if status == 401 {
            self.session.disconnect();
            return Err(Error::InvalidKey);
        }
        if status == 403 {
            return Err(Error::MissingScope("agent:read"));
        }
        if status != 200 {
            return Err(Error::Http(status));
        }
        let body = self.decode(response)?;
        let devices = body["devices"].as_array().ok_or(Error::BadResponse)?;
        Ok(devices
            .iter()
            .filter_map(|device| {
                let id = device["id"].as_str()?;
                let name = device["name"].as_str()?.trim();
                if name.is_empty() || name.contains(id) || Uuid::parse_str(name).is_ok() {
                    return None;
                }
                Some((id.to_owned(), name.to_owned()))
            })
            .collect())
    }
    fn public_json(&self, request: RequestBuilder, write: bool) -> Result<Value> {
        let (status, response) =
            self.request(request.header("Accept", "application/json"), write)?;
        match status {
            200..=299 => self.decode(response),
            401 => {
                self.session.disconnect();
                Err(Error::InvalidKey)
            }
            403 => {
                let body = self.decode(response).unwrap_or_default();
                match body["code"].as_str() {
                    Some("VERIFIED_MACHINE_REQUIRED") => Err(Error::Action(
                        "Open ScholarCal on this computer and choose Connect this agent.",
                    )),
                    Some(_) => Err(Error::Action(
                        "Access denied. Check the device connection and owner approval.",
                    )),
                    None => Err(Error::MissingScope(if write {
                        "agent:write"
                    } else {
                        "agent:read"
                    })),
                }
            }
            429 => Err(Error::RateLimited),
            _ => Err(Error::Http(status)),
        }
    }
    fn send<T: DeserializeOwned>(&self, request: RequestBuilder, write: bool) -> Result<T> {
        let (status, response) = self.request(request, write)?;
        match status {
            401 => {
                self.session.disconnect();
                return Err(Error::InvalidKey);
            }
            403 => {
                if write {
                    self.session.deny_writes()
                }
                return Err(Error::MissingScope(if write {
                    "agent:write"
                } else {
                    "agent:read"
                }));
            }
            429 => return Err(Error::RateLimited),
            200 | 201 | 409 => {}
            _ => return Err(Error::Http(status)),
        }
        let value = self.decode(response)?;
        if status == 409 {
            match value.get("code").and_then(Value::as_str) {
                Some("COMMAND_IN_PROGRESS") => return Err(Error::InProgress),
                Some(_) => return Err(Error::Http(status)),
                None => {}
            }
            let body: Conflict = serde_json::from_value(value).map_err(|_| Error::BadResponse)?;
            return Err(Error::Conflict(body.conflicts));
        }
        if value.get("success") != Some(&Value::Bool(true)) {
            return Err(Error::BadResponse);
        }
        serde_json::from_value(value).map_err(|_| Error::BadResponse)
    }
    fn request(
        &self,
        request: RequestBuilder,
        write: bool,
    ) -> Result<(u16, reqwest::blocking::Response)> {
        let auth = self.session.authorization(write)?;
        let response = request
            .header(AUTHORIZATION, auth)
            .send()
            .map_err(|_| Error::Network)?;
        let status = response.status().as_u16();
        Ok((status, response))
    }
    fn decode(&self, response: reqwest::blocking::Response) -> Result<Value> {
        let mut bytes = Vec::new();
        response
            .take(MAX_BODY + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Network)?;
        if bytes.len() as u64 > MAX_BODY {
            return Err(Error::BadResponse);
        }
        let mut value: Value = serde_json::from_slice(&bytes).map_err(|_| Error::BadResponse)?;
        self.session.with_credential(false, |key| {
            sanitize(&mut value, key);
            Ok(())
        })?;
        Ok(value)
    }
    fn window(&self, path: &str, start: Moment, end: Moment) -> Result<Window> {
        if end <= start {
            return Err(Error::InvalidEvent);
        }
        let request = self
            .client
            .get(format!("{}/{path}", self.base))
            .query(&[("start", utc(start)), ("end", utc(end))]);
        let mut rows: Rows = self.send(request, false)?;
        rows.data.sort_by_key(|e| e.start);
        Ok(Window {
            events: rows.data,
            truncated: rows.truncated,
            connected_partial: rows.connected_partial,
        })
    }
}
impl Calendar for LiveCalendar {
    fn list_events(&self, start: Moment, end: Moment) -> Result<Window> {
        self.window("events", start, end)
    }
    fn agenda_events(&self, start: Moment, end: Moment) -> Result<Window> {
        let mut window = self.list_events(start, end)?;
        let pad = chrono::Duration::days(7);
        let selected = match self.connected(start - pad, end + pad) {
            Ok(rows) => rows,
            Err(e @ (Error::InvalidKey | Error::MissingScope(_))) => return Err(e),
            Err(_) => {
                window.connected_partial = true;
                return Ok(window);
            }
        };
        window.truncated |= selected.truncated;
        window.connected_partial |= selected.connected_partial;
        let mut ids: HashSet<_> = window.events.iter().map(|e| e.id.clone()).collect();
        window
            .events
            .extend(selected.events.into_iter().filter(|event| {
                event.start < end && event.end > start && ids.insert(event.id.clone())
            }));
        window.events.sort_by_key(|event| event.start);
        Ok(window)
    }
    fn availability(&self, start: Moment, end: Moment) -> Result<Window> {
        self.window("calendar/availability", start, end)
    }
    fn usage(&self) -> Result<Usage> {
        self.send(self.client.get(format!("{}/usage", self.base)), false)
    }
    fn create_event(&mut self, r: &EventRequest, force: bool) -> Result<Event> {
        let body = Create {
            title: &r.title,
            start_time: utc(r.start),
            end_time: utc(r.end),
            force,
            location: r.location.as_deref(),
            idempotency_key: r.idempotency_key,
        };
        let request = self
            .client
            .post(format!("{}/events", self.base))
            .json(&body);
        self.send::<Created>(request, true)?
            .data
            .ok_or(Error::EventGone)
    }
}

#[cfg(test)]
mod tests;
