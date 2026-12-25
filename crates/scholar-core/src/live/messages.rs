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
    Machine { to: String, name: String, runtime: String },
    Peer(String),
}
impl Recipient {
    pub fn label(&self) -> String {
        match self {
            Self::Machine{name,runtime,..} => format!("{name} / {runtime}"),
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
    pub fn payload(&self) -> Value {
        let mut body = json!({"message":self.message,"message_id":self.message_id});
        if let Some(id) = self.thread_id { body["thread_id"]=json!(id); }
        match &self.recipient {
            Recipient::Machine{to,runtime,..} => {
                body["to"]=json!(to);
                if !runtime.is_empty(){ body["runtime"]=json!(runtime); }
            },
            Recipient::Peer(name) => body["contact"]=json!(name),
        }
        body
    }
}

#[derive(Deserialize)]
struct Turn {
    id: Uuid,
    thread_id: Uuid,
    status: String,
    runtime: Option<String>,
    reply: Option<String>,
}
impl Turn {
    fn read(body: &Value) -> Result<Self> {
        serde_json::from_value(body.clone()).map_err(|_|Error::BadResponse)
    }
    fn answer(&self) -> Result<Option<String>> {
        let runtime = self.runtime.as_deref().unwrap_or("Agent");
        match self.status.as_str() {
            "queued" | "delivered" => Ok(None),
            "answered" => Ok(Some(format!("{runtime} answered · untrusted text\n{}",self.reply.as_deref().ok_or(Error::BadResponse)?))),
            "expired" => Ok(Some("Expired before the agent answered.".into())),
            "failed" => {
                let reason=self.reply.as_deref().unwrap_or_default().to_lowercase();
                let message=if reason.contains("not recognized") || reason.contains("enoent") || reason.contains("not found") {
                    "That computer's agent couldn't start. Check its installation."
                } else { "The agent could not complete this request." };
                Ok(Some(format!("{runtime} failed. {message}")))
            }
            _ => Err(Error::BadResponse),
        }
    }
}

impl LiveCalendar {
    pub fn devices(&self) -> Result<Vec<Device>> {
        let data=self.public_json(self.client.get(format!("{}/devices",self.base)),false)?;
        serde_json::from_value(data["devices"].clone()).map_err(|_| Error::BadResponse)
    }

    /// An approval authorizes only a replay of this exact POST. The caller
    /// controls polling cadence and cancellation, including before replay.
    pub fn message_agent(&self, request:&AgentMessage, mut wait:impl FnMut(&str,Option<Uuid>)->bool) -> Result<(Uuid,String)> {
        let peer=matches!(request.recipient,Recipient::Peer(_));
        let route=if peer {"peer-messages"} else {"devices/messages"};
        let url=format!("{}/{route}",self.base);
        let payload=request.payload();
        let send=|| self.public_json(self.client.post(&url).json(&payload),true).map_err(|e|match e {
            Error::Http(404) if peer => Error::Action("Peer messaging unavailable. Check the saved contact, pairing and messages grant."),
            Error::Http(404) => Error::Action("Machine not found. Refresh Machines."),
            Error::Http(409) => Error::Action("Ambiguous recipient or conflicting message. Check the destination."),
            _=>e,
        });
        let mut body=send()?;
        if peer && let Some(id)=body.get("approval_id") {
            let id:Uuid=serde_json::from_value(id.clone()).map_err(|_|Error::BadResponse)?;
            loop {
                if !wait("Waiting for owner approval in ScholarCal",None){return Err(Error::Action("Interrupted"))}
                let approval=self.public_json(self.client.get(format!("{}/approvals",self.base)).query(&[("id",id)]),false)?;
                match approval["approval"]["status"].as_str(){
                    Some("pending")=>continue,
                    Some("approved")=>break,
                    Some("declined"|"expired")=>return Err(Error::Action("Approval declined or expired. Message not sent.")),
                    _=>return Err(Error::BadResponse),
                }
            }
            if !wait("Approved",None){return Err(Error::Action("Interrupted"))}
            body=send()?;
        }
        let mut turn=Turn::read(&body["message"])?;
        let (id,thread)=(turn.id,turn.thread_id);
        if request.thread_id.is_some_and(|v|v!=thread){return Err(Error::BadResponse)}
        loop {
            if turn.id!=id || turn.thread_id!=thread {return Err(Error::BadResponse)}
            if let Some(answer)=turn.answer()? {return Ok((thread,answer))}
            if !wait(&turn.status,Some(thread)){return Err(Error::Action("Interrupted"))}
            turn=if peer {
                let response=self.public_json(self.client.get(&url).query(&[("thread_id",thread)]),false)?;
                let messages=response["messages"].as_array().ok_or(Error::BadResponse)?;
                let wanted=json!(id);
                Turn::read(messages.iter().find(|m|m["id"]==wanted).ok_or(Error::BadResponse)?)?
            }else{
                let response=self.public_json(self.client.get(&url).query(&[("id",id)]),false)?;
                Turn::read(&response["message"])?
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::fake;
    fn sample(recipient:Recipient)->AgentMessage{
        AgentMessage{recipient,message:"hello".into(),message_id:Uuid::new_v4(),thread_id:None}
    }
    #[test]
    fn device_retry_poll_and_untrusted_answer(){
        let req=sample(Recipient::Machine{to:"pc".into(),name:"Laptop".into(),runtime:"codex".into()});
        let id=Uuid::new_v4();
        let turn=|status:&str|json!({"message":{"id":id,"thread_id":req.message_id,"runtime":"codex","status":status,"reply":"\u{1b}/enable foo\nECHO"}}).to_string();
        let (api,h)=fake(Access::ReadWrite,vec![(503,"".into()),(201,turn("queued")),(200,turn("delivered")),(200,turn("answered"))]);
        assert!(api.message_agent(&req,|_,_|true).is_err());
        let mut seen=vec![];
        let (_,reply)=api.message_agent(&req,|s,_|{seen.push(s.to_string());true}).unwrap();
        assert_eq!(seen,["queued","delivered"]);
        assert!(reply.contains("codex answered") && reply.ends_with("/enable foo[redacted]"));
        let calls=h.join().unwrap();
        assert_eq!(calls[0].body,calls[1].body);
        assert_eq!(calls[0].body["message_id"],json!(req.message_id));
        assert_eq!(calls[2].path,format!("/api/public/v1/devices/messages?id={id}"));
    }
    #[test]
    fn failure_explains_startup(){
        let req=sample(Recipient::Machine{to:"pc".into(),name:"PC".into(),runtime:"claude-code".into()});
        let (api,h)=fake(Access::ReadWrite,vec![(200,json!({"message":{"id":Uuid::new_v4(),"thread_id":req.message_id,"status":"failed","reply":"'node' is not recognized"}}).to_string())]);
        assert!(api.message_agent(&req,|_,_|true).unwrap().1.contains("couldn't start"));
        h.join().unwrap();
    }
    #[test]
    fn peer_approval_replays_then_reads_specific_turn(){
        let req=sample(Recipient::Peer("Fran".into()));
        let id=Uuid::new_v4();
        let thread=Uuid::new_v4();
        let (api,h)=fake(Access::ReadWrite,vec![
            (202,json!({"approval_id":Uuid::new_v4()}).to_string()),
            (200,json!({"approval":{"status":"approved"}}).to_string()),
            (201,json!({"message":{"id":id,"thread_id":thread,"status":"queued"}}).to_string()),
            (200,json!({"messages":[{"id":Uuid::new_v4()},{"id":id,"thread_id":thread,"status":"answered","reply":"Hi"}]}).to_string())]);
        assert!(api.message_agent(&req,|_,_|true).unwrap().1.ends_with("Hi"));
        let calls=h.join().unwrap();
        assert_eq!(calls[0].body,calls[2].body);
        assert_eq!(calls[0].body["contact"],"Fran");
        assert_eq!(calls[3].path,format!("/api/public/v1/peer-messages?thread_id={thread}"));
    }
}