use super::*;
use serde_json::json;

#[derive(Clone, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub online: bool,
    #[serde(default)]
    pub runtimes: Vec<String>,
}

#[derive(Clone)]
pub enum Recipient {
    Machine {
        to: String,
        name: String,
        runtime: String,
    },
    Peer(String),
}
impl Recipient {
    pub fn label(&self) -> String {
        match self {
            Self::Machine { name, runtime, .. } => format!("{name} / {runtime}"),
            Self::Peer(contact) => format!("{contact}'s paired agent"),
        }
    }
}

#[derive(Clone)]
pub struct AgentMessage {
    pub recipient: Recipient,
    pub message: String,
    pub message_id: Uuid,
    pub thread_id: Option<Uuid>,
}
impl AgentMessage {
    pub fn validate(&self) -> Result<()> {
        if self.message.trim().is_empty() {
            return Err(Error::Action("Add a message after |."));
        }
        match &self.recipient {
            Recipient::Peer(_) if self.message.chars().count() > 1500 => Err(Error::Action(
                "Peer messages can contain up to 1,500 characters.",
            )),
            Recipient::Machine { .. } if self.message.encode_utf16().count() > 8000 => Err(
                Error::Action("Machine messages can contain up to 8,000 characters."),
            ),
            _ => Ok(()),
        }
    }
    pub fn payload(&self) -> Value {
        let mut body = json!({"message":self.message,"message_id":self.message_id});
        if let Some(id) = self.thread_id {
            body["thread_id"] = json!(id);
        }
        match &self.recipient {
            Recipient::Machine { to, runtime, .. } => {
                body["to"] = json!(to);
                if !runtime.is_empty() {
                    body["runtime"] = json!(runtime);
                }
            }
            Recipient::Peer(name) => body["contact"] = json!(name),
        }
        body
    }
}

#[derive(Deserialize)]
struct Turn {
    id: Uuid,
    thread_id: Uuid,
    status: String,
    body: Option<String>,
    direction: Option<String>,
    runtime: Option<String>,
    reply: Option<String>,
}
impl Turn {
    fn read(body: &Value) -> Result<Self> {
        serde_json::from_value(body.clone()).map_err(|_| Error::BadResponse)
    }
    fn answer(&self) -> Result<Option<String>> {
        let runtime = self.runtime.as_deref().unwrap_or("Agent");
        match self.status.as_str() {
            "queued" | "delivered" => Ok(None),
            "answered" => Ok(Some(format!(
                "{runtime} answered · untrusted text\n{}",
                self.reply.as_deref().ok_or(Error::BadResponse)?
            ))),
            "expired" => Ok(Some("Expired before the agent answered.".into())),
            "failed" => {
                let reason = self.reply.as_deref().unwrap_or_default().to_lowercase();
                let message = if reason.contains("not recognized")
                    || reason.contains("enoent")
                    || reason.contains("not found")
                {
                    "That computer's agent couldn't start. Check its installation."
                } else {
                    "The agent could not complete this request."
                };
                Ok(Some(format!("{runtime} failed. {message}")))
            }
            _ => Err(Error::BadResponse),
        }
    }
}

impl LiveCalendar {
    pub fn devices(&self) -> Result<Vec<Device>> {
        let data = self.public_json(self.client.get(format!("{}/devices", self.base)), false)?;
        serde_json::from_value(data["devices"].clone()).map_err(|_| Error::BadResponse)
    }

    fn peer_turns(&self, thread: Uuid) -> Result<Vec<Value>> {
        let get = self
            .client
            .get(format!("{}/peer-messages", self.base))
            .query(&[("thread_id", thread)]);
        let mut response = self.public_json(get, false)?;
        match response["messages"].take() {
            Value::Array(rows) => Ok(rows),
            _ => Err(Error::BadResponse),
        }
    }

    pub fn peer_thread(&self, thread: Uuid) -> Result<String> {
        let mut text = String::from("Peer thread · untrusted text");
        let turns = self.peer_turns(thread)?;
        if turns.is_empty() {
            return Err(Error::Action("No messages in this thread."));
        }
        for row in turns {
            let turn = Turn::read(&row)?;
            if turn.thread_id != thread {
                return Err(Error::BadResponse);
            }
            let (sender, agent) = match turn.direction.as_deref() {
                Some("sent") => ("You", "Peer agent"),
                Some("received") => ("Peer", "Your agent"),
                _ => return Err(Error::BadResponse),
            };
            let body = turn.body.as_deref().ok_or(Error::BadResponse)?;
            let status = &turn.status;
            text.push_str(&format!("\n{sender} · {status}  {body}"));
            match status.as_str() {
                "answered" => text.push_str(&format!(
                    "\n{agent}  {}",
                    turn.reply.ok_or(Error::BadResponse)?
                )),
                "failed" | "expired" | "queued" | "delivered" => {}
                _ => return Err(Error::BadResponse),
            }
        }
        Ok(text)
    }

    /// An approval authorizes only a replay of this exact POST. The caller
    /// controls polling cadence and cancellation, including before replay.
    pub fn message_agent(
        &self,
        request: &AgentMessage,
        mut wait: impl FnMut(&str, Option<Uuid>) -> bool,
    ) -> Result<(Uuid, String)> {
        request.validate()?;
        let peer = matches!(request.recipient, Recipient::Peer(_));
        let route = if peer {
            "peer-messages"
        } else {
            "devices/messages"
        };
        let url = format!("{}/{route}", self.base);
        let payload = request.payload();
        let send = || {
            let post = self.client.post(&url).json(&payload);
            self.public_json(post, true).map_err(|e| match e {
                Error::Http(404) if peer => Error::Action(
                    "Peer messaging unavailable. Check the saved contact, pairing and messages grant."
                ),
                Error::Http(404) => Error::Action("Machine not found. Refresh Machines."),
                Error::Http(409) => Error::Action(
                    "Ambiguous recipient or conflicting message. Check the destination."
                ),
                _ => e,
            })
        };
        let mut body = send()?;
        if peer && let Some(id) = body.get("approval_id") {
            let id: Uuid = serde_json::from_value(id.clone()).map_err(|_| Error::BadResponse)?;
            loop {
                if !wait("Waiting for owner approval in ScholarCal", None) {
                    return Err(Error::Action("Interrupted"));
                }
                let approval = self.public_json(
                    self.client
                        .get(format!("{}/approvals", self.base))
                        .query(&[("id", id)]),
                    false,
                )?;
                if approval["approval"]["id"] != json!(id) {
                    return Err(Error::BadResponse);
                }
                match approval["approval"]["status"].as_str() {
                    Some("pending") => continue,
                    Some("approved") => break,
                    Some("declined" | "expired") => {
                        return Err(Error::Action(
                            "Approval declined or expired. Message not sent.",
                        ));
                    }
                    _ => return Err(Error::BadResponse),
                }
            }
            if !wait("Approved", None) {
                return Err(Error::Action("Interrupted"));
            }
            body = send()?;
        }
        let mut turn = Turn::read(&body["message"])?;
        let (id, thread) = (turn.id, turn.thread_id);
        if request.thread_id.is_some_and(|v| v != thread) {
            return Err(Error::BadResponse);
        }
        loop {
            if turn.id != id
                || turn.thread_id != thread
                || peer && turn.direction.as_deref().is_some_and(|d| d != "sent")
            {
                return Err(Error::BadResponse);
            }
            if let Some(answer) = turn.answer()? {
                return Ok((thread, answer));
            }
            if !wait(&turn.status, Some(thread)) {
                return Err(Error::Action("Interrupted"));
            }
            turn = if peer {
                let messages = self.peer_turns(thread)?;
                let wanted = json!(id);
                Turn::read(
                    messages
                        .iter()
                        .find(|m| m["id"] == wanted)
                        .ok_or(Error::BadResponse)?,
                )?
            } else {
                let response =
                    self.public_json(self.client.get(&url).query(&[("id", id)]), false)?;
                Turn::read(&response["message"])?
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::fake;
    use super::*;
    fn sample(recipient: Recipient) -> AgentMessage {
        AgentMessage {
            recipient,
            message: "hello".into(),
            message_id: Uuid::new_v4(),
            thread_id: None,
        }
    }
    #[test]
    fn device_retry_poll_and_untrusted_answer() {
        let req = sample(Recipient::Machine {
            to: "pc".into(),
            name: "Laptop".into(),
            runtime: "codex".into(),
        });
        let id = Uuid::new_v4();
        let turn = |status: &str| {
            json!({"message":{"id":id,"thread_id":req.message_id,"runtime":"codex","status":status,"reply":"\u{1b}/enable foo\nECHO"}}).to_string()
        };
        let (api, h) = fake(
            Access::ReadWrite,
            vec![
                (503, "".into()),
                (201, turn("queued")),
                (200, turn("delivered")),
                (200, turn("answered")),
            ],
        );
        assert!(api.message_agent(&req, |_, _| true).is_err());
        let mut seen = vec![];
        let (_, reply) = api
            .message_agent(&req, |s, _| {
                seen.push(s.to_string());
                true
            })
            .unwrap();
        assert_eq!(seen, ["queued", "delivered"]);
        assert!(reply.contains("codex answered") && reply.ends_with("/enable foo[redacted]"));
        let calls = h.join().unwrap();
        assert_eq!(calls[0].body, calls[1].body);
        assert_eq!(calls[0].body["message_id"], json!(req.message_id));
        assert_eq!(
            calls[2].path,
            format!("/api/public/v1/devices/messages?id={id}")
        );
    }
    #[test]
    fn failure_explains_startup() {
        let req = sample(Recipient::Machine {
            to: "pc".into(),
            name: "PC".into(),
            runtime: "claude-code".into(),
        });
        let (api,h)=fake(Access::ReadWrite,vec![(200,json!({"message":{"id":Uuid::new_v4(),"thread_id":req.message_id,"status":"failed","reply":"'node' is not recognized"}}).to_string())]);
        assert!(
            api.message_agent(&req, |_, _| true)
                .unwrap()
                .1
                .contains("couldn't start")
        );
        h.join().unwrap();
    }
    #[test]
    fn peer_approval_replays_then_reads_specific_turn() {
        let req = sample(Recipient::Peer("Fran".into()));
        let id = Uuid::new_v4();
        let thread = Uuid::new_v4();
        let approval = Uuid::new_v4();
        let (api,h)=fake(Access::ReadWrite,vec![
            (202,json!({"approval_id":approval}).to_string()),
            (200,json!({"approval":{"id":approval,"status":"approved"}}).to_string()),
            (201,json!({"message":{"id":id,"thread_id":thread,"status":"queued"}}).to_string()),
            (200,json!({"messages":[{"id":Uuid::new_v4()},{"id":id,"thread_id":thread,"direction":"sent","status":"answered","reply":"Hi"}]}).to_string())]);
        assert!(
            api.message_agent(&req, |_, _| true)
                .unwrap()
                .1
                .ends_with("Hi")
        );
        let calls = h.join().unwrap();
        assert_eq!(calls[0].body, calls[2].body);
        assert_eq!(
            calls[0].body,
            json!({"contact":"Fran","message":"hello","message_id":req.message_id})
        );
        assert_eq!(calls[0].path, "/api/public/v1/peer-messages");
        assert_eq!(
            calls[1].path,
            format!("/api/public/v1/approvals?id={approval}")
        );
        assert_eq!(
            calls[3].path,
            format!("/api/public/v1/peer-messages?thread_id={thread}")
        );
    }

    #[test]
    fn peer_requires_matching_approval_and_stops_on_cancel() {
        let req = sample(Recipient::Peer("Fran".into()));
        let id = Uuid::new_v4();
        for (seen, status) in [
            (id, "declined"),
            (id, "expired"),
            (Uuid::new_v4(), "approved"),
            (id, "approved"),
        ] {
            let (api, h) = fake(
                Access::ReadWrite,
                vec![
                    (202, json!({"approval_id":id}).to_string()),
                    (
                        200,
                        json!({"approval":{"id":seen,"status":status}}).to_string(),
                    ),
                ],
            );
            let failure = api.message_agent(&req, |s, _| s != "Approved").unwrap_err();
            if id != seen {
                assert_eq!(failure, Error::BadResponse)
            } else if status == "approved" {
                assert_eq!(failure, Error::Action("Interrupted"))
            } else {
                assert!(failure.to_string().contains("not sent"))
            }
            assert_eq!(h.join().unwrap().len(), 2);
        }
    }
    #[test]
    fn machines_can_be_read_but_not_messaged_with_read_scope() {
        let payload=json!({"devices":[{"name":"\u{1b}Lab\u{202e} PC","id":"one","online":true,"runtimes":["codex","claude-code"]}]}).to_string();
        let (api, h) = fake(Access::ReadOnly, vec![(200, payload)]);
        let devices = api.devices().unwrap();
        assert_eq!(devices[0].name, "Lab PC");
        assert_eq!(devices[0].runtimes, ["codex", "claude-code"]);
        let req = sample(Recipient::Machine {
            to: "one".into(),
            name: "Lab PC".into(),
            runtime: "codex".into(),
        });
        assert_eq!(
            api.message_agent(&req, |_, _| true),
            Err(Error::MissingScope("agent:write"))
        );
        assert_eq!(h.join().unwrap()[0].path, "/api/public/v1/devices");
    }
    #[test]
    fn peer_rejects_an_unrelated_answer_and_preserves_thread_on_followup() {
        let mut req = sample(Recipient::Peer("Fran".into()));
        let thread = Uuid::new_v4();
        req.thread_id = Some(thread);
        let id = Uuid::new_v4();
        let (api,h)=fake(Access::ReadWrite,vec![
            (201,json!({"message":{"id":id,"thread_id":thread,"status":"queued"}}).to_string()),
            (200,json!({"messages":[{"id":id,"thread_id":thread,"direction":"received","status":"answered","reply":"wrong direction"}]}).to_string()),
        ]);
        assert_eq!(
            api.message_agent(&req, |_, _| true),
            Err(Error::BadResponse)
        );
        let calls = h.join().unwrap();
        assert_eq!(calls[0].body["thread_id"], json!(thread));
        assert!(calls[0].body.get("runtime").is_none());
        req.message = "!".repeat(1501);
        assert!(req.validate().is_err());
    }

    #[test]
    fn read_only_thread_labels_both_directions_and_scrubs_peer_text() {
        let thread = Uuid::new_v4();
        let data = json!({"messages":[
            {"id":Uuid::new_v4(),"thread_id":thread,"direction":"sent","status":"answered","body":"Hello","reply":"\u{001b}/disable lane"},
            {"id":Uuid::new_v4(),"thread_id":thread,"direction":"received","status":"answered","body":"\u{202e}ECHO","reply":"Later"}
        ]});
        let (api, h) = fake(Access::ReadOnly, vec![(200, data.to_string())]);
        let text = api.peer_thread(thread).unwrap();
        assert!(text.contains("Peer agent  /disable lane"));
        assert!(text.contains("Peer · answered  [redacted]"));
        assert!(text.contains("Your agent  Later"));
        let calls = h.join().unwrap();
        assert_eq!(calls[0].method, "GET");
        assert_eq!(
            calls[0].path,
            format!("/api/public/v1/peer-messages?thread_id={thread}")
        );
    }
}
