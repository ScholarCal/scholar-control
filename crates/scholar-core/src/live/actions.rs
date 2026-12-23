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
                && let Ok(rows) = serde_json::from_value::<Conflict>(value)
                && !rows.conflicts.is_empty()
            {
                return Err(Error::Conflict(rows.conflicts));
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
    pub fn ask_detailed(&self, action: &Action) -> Result<Assistant> {
        let value = self.post_action(
            "assistant/schedule",
            Some(json!({"message":action.text,"idempotency_key":action.id})),
        )?;
        if value["success"] == false {
            return Err(Error::BadResponse);
        }
        serde_json::from_value(value).map_err(|_| Error::BadResponse)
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

impl DemoCalendar {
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
