use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct CalendarInfo {
    pub id: String,
    pub name: String,
    pub role: Option<String>,
    pub color: Option<String>,
    pub affects_availability: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct CalendarList {
    /// Opaque key for local preferences. Older servers only allow per-key isolation.
    pub account: String,
    pub calendars: Vec<CalendarInfo>,
}

#[derive(Deserialize)]
struct Directory {
    account_id: Option<String>,
    user_id: Option<String>,
    data: Vec<CalendarInfo>,
}

fn account_tag(source: &str, id: &str) -> String {
    let hash = Sha256::new()
        .chain_update(b"scholar-calendars-v1\0")
        .chain_update(source)
        .chain_update(b"\0")
        .chain_update(id)
        .finalize();
    format!("{hash:x}")
}

impl LiveCalendar {
    pub fn calendars(&self) -> Result<CalendarList> {
        let directory: Directory =
            self.send(self.client.get(format!("{}/calendars", self.base)), false)?;
        let mut ids = HashSet::new();
        for calendar in &directory.data {
            if calendar.id.trim().is_empty()
                || calendar.name.trim().is_empty()
                || !ids.insert(&calendar.id)
            {
                return Err(Error::BadResponse);
            }
        }
        let account = match directory.account_id.or(directory.user_id) {
            Some(id) if !id.trim().is_empty() => account_tag("account", &id),
            _ => self
                .session
                .with_credential(false, |key| Ok(account_tag("credential", key)))?,
        };
        Ok(CalendarList {
            account,
            calendars: directory.data,
        })
    }

    pub fn set_availability(&self, id: &str, affects: bool) -> Result<()> {
        // The directory is untrusted. Keep the target to a single path segment.
        if matches!(id, "" | "." | "..")
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.:@".contains(&c))
        {
            return Err(Error::BadResponse);
        }
        let request = self
            .client
            .patch(format!("{}/calendars/{id}", self.base))
            .json(&json!({"affects_availability": affects}));
        let response: Value = self.send(request, true)?;
        let data = &response["data"];
        if data["id"] != id || data["affects_availability"] != affects {
            return Err(Error::BadResponse);
        }
        Ok(())
    }
}
