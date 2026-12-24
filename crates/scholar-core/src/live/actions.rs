use super::*;
use serde_json::json;

/// One user intent. Keep this object for any explicit replay.
#[derive(Clone)]
pub struct Action {
    text: String,
    id: Uuid,
}

impl Action {
    pub fn new(text: String) -> Self {
        Self {
            text,
            id: Uuid::new_v4(),
        }
    }
    pub fn with_request_id(text: String, id: Uuid) -> Self {
        Self { text, id }
    }
    pub fn message(&self) -> &str {
        &self.text
    }
    fn title(&self) -> String {
        let mut length = 0;
        self.text
            .trim()
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .take_while(|c| {
                length += c.len_utf16();
                length <= 300
            })
            .collect()
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Note {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Assistant {
    pub stage: String,
    pub status: Option<String>,
    pub assistant_message: Option<String>,
    pub workflow_id: Option<Uuid>,
    #[serde(alias = "eventId")]
    pub event_id: Option<String>,
    pub steps: Option<Vec<Value>>,
    pub intent: Option<Value>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct Undo {
    pub workflow_id: Uuid,
    pub canceled_event_ids: Vec<String>,
}

fn failure(status: u16, value: &Value) -> Error {
    let reset = value
        .get("reset_at")
        .and_then(Value::as_str)
        .and_then(|s| s.parse().ok());
    match value["code"].as_str().or_else(|| value["error"].as_str()) {
        Some("QUOTA_EXCEEDED" | "USAGE_LIMIT_REACHED") => Error::Allowance("Plan allowance", reset),
        Some("INSUFFICIENT_CREDITS" | "AGENT_SPEND_CAP_REACHED") => {
            Error::Allowance("Credit allowance", reset)
        }
        Some("UPGRADE_REQUIRED") => Error::Action("Your plan does not include this feature."),
        Some("AGENT_WRITE_FORBIDDEN" | "WALLET_SUSPENDED") => {
            Error::Action("The account policy blocks this write.")
        }
        Some("COMMAND_IN_PROGRESS") => {
            Error::Action("Assistant command in progress. Check your calendar before trying again.")
        }
        Some("WORKFLOW_NOT_UNDOABLE" | "WORKFLOW_HAS_NO_UNDO_RECEIPTS") => {
            Error::Action("This workflow has no completed changes available to undo.")
        }
        _ => match status {
            403 => Error::MissingScope("agent:write"),
            429 => Error::RateLimited,
            410 => Error::Action("The seven-day undo window has ended."),
            409 if value["stage"] == "conflict" => {
                Error::Action("Scheduling conflict. Check your calendar.")
            }
            409 if value["stage"] == "command_in_progress" => {
                Error::Action("Assistant command in progress.")
            }
            _ => Error::Http(status),
        },
    }
}

impl LiveCalendar {
    fn post_action(&self, path: &str, body: Option<Value>) -> Result<Value> {
        self.post_receipt(path, body, false)
    }
    fn post_receipt(&self, path: &str, body: Option<Value>, review: bool) -> Result<Value> {
        let mut request = self.client.post(format!("{}/{path}", self.base));
        if let Some(body) = body {
            request = request.json(&body);
        }
        let (status, response) = self.request(request, true)?;
        if status == 401 {
            self.session.disconnect();
            return Err(Error::WriteDenied);
        }
        if !matches!(status, 200 | 201 | 207) {
            let value = self.decode(response).unwrap_or_default();
            let error = failure(status, &value);
            if status == 409
                && value["stage"] == "conflict"
                && value["code"] != "COMMAND_IN_PROGRESS"
                && value["error"] != "COMMAND_IN_PROGRESS"
            {
                if review {
                    return Ok(value);
                }
                if let Ok(rows) = serde_json::from_value::<Conflict>(value)
                    && !rows.conflicts.is_empty()
                {
                    return Err(Error::Conflict(rows.conflicts));
                }
            }
            if matches!(error, Error::MissingScope(_)) {
                self.session.deny_writes();
            }
            return Err(error);
        }
        let value = self.decode(response)?;
        if status == 207 {
            let done = serde_json::from_value(value["canceled_event_ids"].clone())
                .map_err(|_| Error::BadResponse)?;
            let failed = value["receipts"]
                .as_array()
                .ok_or(Error::BadResponse)?
                .iter()
                .filter(|r| r["http_status"].as_u64().is_some_and(|n| n >= 400))
                .filter_map(|r| r["event_id"].as_str().map(String::from))
                .collect();
            return Err(Error::PartialUndo(done, failed));
        }
        Ok(value)
    }

    pub fn note(&self, action: &Action) -> Result<Note> {
        let body = json!({
            "title": action.title(),
            "markdown": action.text,
            "client_mutation_id": action.id
        });
        let value = self.post_action("notes", Some(body))?;
        if value["success"] != true {
            return Err(Error::BadResponse);
        }
        serde_json::from_value(value["note"].clone()).map_err(|_| Error::BadResponse)
    }

    /// May commit immediately. Call only after obtaining authorization.
    pub fn ask(&self, action: &Action) -> Result<Assistant> {
        self.ask_detailed(action).map_err(|e| match e {
            Error::Conflict(_) => Error::Action("Scheduling conflict. Check your calendar."),
            other => other,
        })
    }
    fn schedule_receipt(&self, action: &Action, review: bool) -> Result<Value> {
        let value = self.post_receipt(
            "assistant/schedule",
            Some(json!({"message":action.text,"idempotency_key":action.id})),
            review,
        )?;
        if value["success"] == false && !(review && value["stage"] == "conflict") {
            return Err(Error::BadResponse);
        }
        Ok(value)
    }
    pub fn ask_detailed(&self, action: &Action) -> Result<Assistant> {
        serde_json::from_value(self.schedule_receipt(action, false)?)
            .map_err(|_| Error::BadResponse)
    }

    /// Keep the assistant receipt even if an optional time-zone lookup fails.
    /// Any new direct request still requires separate review and confirmation.
    pub fn review_schedule(&self, action: &Action) -> Result<ScheduleReview> {
        ScheduleReview::parse(self.schedule_receipt(action, true)?, || {
            let context: Value = self
                .send(self.client.get(format!("{}/context", self.base)), false)
                .ok()?;
            context["data"]["timezone"].as_str()?.parse().ok()
        })
    }

    pub fn undo(&self, id: Uuid) -> Result<Undo> {
        let value = self.post_action(&format!("assistant/workflows/{id}/undo"), None)?;
        if value["success"] != true {
            return Err(Error::BadResponse);
        }
        let result: Undo = serde_json::from_value(value).map_err(|_| Error::BadResponse)?;
        if result.workflow_id != id {
            return Err(Error::BadResponse);
        }
        Ok(result)
    }
}

/// TUI-only receipt. The one-line command still serializes Assistant unchanged.
pub struct ScheduleReview {
    pub assistant: Assistant,
    pub draft: Option<EventRequest>,
    pub conflicts: Vec<Event>,
}

impl ScheduleReview {
    fn parse(body: Value, zone: impl FnOnce() -> Option<chrono_tz::Tz>) -> Result<Self> {
        let draft = personal_draft(&body, zone);
        let conflicts = body["conflicts"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let mut item = item.clone();
                if let Some(row) = item.as_object_mut() {
                    row.entry("id").or_insert_with(|| json!(""));
                }
                serde_json::from_value(item).ok()
            })
            .collect();
        let assistant = serde_json::from_value(body).map_err(|_| Error::BadResponse)?;
        Ok(Self {
            assistant,
            draft,
            conflicts,
        })
    }
}

// Restrict conversion to a single, explicitly uncommitted personal create.
// In particular a workflow, recurrence or meeting invitation cannot be turned
// into a single direct /events write.
fn personal_draft(
    body: &Value,
    zone: impl FnOnce() -> Option<chrono_tz::Tz>,
) -> Option<EventRequest> {
    use chrono::{TimeZone, Timelike};
    let intent = &body["intent"];
    let event = &intent["event"];
    if !matches!(
        body["stage"].as_str(),
        Some("proposed" | "proposal" | "conflict")
    ) || !matches!(
        body["status"].as_str(),
        None | Some("proposed" | "conflict")
    ) || !body["event_id"].is_null()
        || !body["eventId"].is_null()
        || !body["workflow_id"].is_null()
        || body["requiresConfirmation"] == false
        || body["committed"] == true
        || intent["action"] != "create"
        || ["id", "shared_calendar_id", "calendar_id", "recurrence_rule"]
            .iter()
            .any(|k| !event[*k].is_null())
        || [
            "participants",
            "attendees",
            "target_providers",
            "target_calendar_ids",
        ]
        .iter()
        .any(|k| !event[*k].is_null() && !event[*k].as_array().is_some_and(Vec::is_empty))
        || ["addZoom", "addMeet", "addTeams"]
            .iter()
            .any(|k| intent[*k] == true)
        || event["all_day"] == true
    {
        return None;
    }
    let title = event["title"].as_str()?;
    let location = event["location"].as_str().map(str::to_owned);
    let normalized = &body["normalized"];
    let (start, end): (Moment, Moment) = if !normalized.is_null() {
        (
            normalized["start_time_iso"].as_str()?.parse().ok()?,
            normalized["end_time_iso"].as_str()?.parse().ok()?,
        )
    } else {
        let from = event["start_time"].as_str()?;
        let to = event["end_time"].as_str()?;
        if let (Ok(a), Ok(b)) = (from.parse::<Moment>(), to.parse::<Moment>()) {
            (a, b)
        } else {
            let date = event["date"].as_str()?;
            let tz = zone()?;
            let local = |date: &str, time: &str| {
                let wall = chrono::NaiveDateTime::parse_from_str(
                    &format!("{date} {time}"),
                    "%Y-%m-%d %H:%M",
                )
                .ok()?;
                tz.from_local_datetime(&wall)
                    .single()
                    .map(|t| t.with_timezone(&Local))
            };
            (
                local(date, from)?,
                local(event["end_date"].as_str().unwrap_or(date), to)?,
            )
        }
    };
    if [start, end]
        .iter()
        .any(|time| time.second() != 0 || time.nanosecond() != 0)
        || (end - start).num_minutes() > 1440
        || title.contains(" | ")
    {
        return None;
    }
    EventRequest::new(title.into(), start, end, location).ok()
}

impl DemoCalendar {
    pub fn review_schedule(&self, action: &Action) -> Result<ScheduleReview> {
        if action.message().eq_ignore_ascii_case("propose lab") {
            let start = Local::now()
                .date_naive()
                .and_hms_opt(16, 30, 0)
                .and_then(|time| time.and_local_timezone(Local).single())
                .ok_or(Error::InvalidEvent)?;
            let end = start + chrono::Duration::minutes(330);
            return ScheduleReview::parse(
                json!({
                    "stage":"proposed","assistant_message":"Review this sample personal event.",
                    "intent":{"action":"create","event":{"title":"Lab","start_time":utc(start),"end_time":utc(end)}}
                }),
                || None,
            );
        }
        Ok(ScheduleReview {
            assistant: self.ask(action)?,
            draft: None,
            conflicts: Vec::new(),
        })
    }
    pub fn ask_detailed(&self, action: &Action) -> Result<Assistant> {
        self.ask(action)
    }
    pub fn note(&self, action: &Action) -> Result<Note> {
        Ok(Note {
            id: "sample-note".into(),
            title: clean(&action.title()),
        })
    }
    pub fn ask(&self, action: &Action) -> Result<Assistant> {
        Ok(Assistant {
            stage: "workflow".into(),
            status: Some("completed".into()),
            assistant_message: Some(format!("Simulated request: {}", clean(&action.text))),
            workflow_id: Some(Uuid::from_u128(1)),
            event_id: None,
            steps: None,
            intent: None,
        })
    }
    pub fn undo(&self, id: Uuid) -> Result<Undo> {
        Ok(Undo {
            workflow_id: id,
            canceled_event_ids: vec!["sample-event".into()],
        })
    }
}
