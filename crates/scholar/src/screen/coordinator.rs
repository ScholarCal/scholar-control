//! One normal Hermes conversation per chat. Only a worker touches the session,
//! even when an interrupted turn is still winding down.
use super::{
    lanes::clean,
    workers::{Outcome, Turn, Update},
};
use scholar_core::Error;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env,
    io::{self, BufRead, BufReader, Read},
    net::{SocketAddr, TcpStream},
    process::{Command, Stdio},
    sync::{Arc, Mutex, atomic::Ordering, mpsc},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket, client::IntoClientRequest};
use uuid::Uuid;

const START: &str =
    "Start Hermes: hermes gateway attach --json --start. Use /recover to reconnect.";
const LOST: &str =
    "Hermes disconnected. Check the session in Hermes. /recover reconnects without resending.";
const INVALID: &str = "Incompatible Hermes gateway. Update Hermes and reconnect.";
const FAILED: &str = "Hermes rejected or interrupted this turn. Check the session in Hermes.";
const LIMIT: usize = 2 * 1024 * 1024;
const POLICY: &str = "You are Scholar's Coordinator. Plan, route and check work. Never edit code yourself. Never execute runner, messaging or calendar operations directly. To propose one action for the user to review in the TUI, reply with only a JSON object containing a single string field called scholar_action. Its value must be one of: /lanes (runner status), /jobs, /enable LANE, /disable LANE, @LANE owner/repo branch :: exact instruction, /today, /week, /free 90m, /add YYYY-MM-DD HH:MM MINUTES TITLE, /ask MESSAGE, /machine NAME | codex | MESSAGE (or use claude-code in place of codex), /peer CONTACT | MESSAGE, /meet CONTACT | MINUTES | YYYY-MM-DD | HH:MM | TITLE. Never claim an action was executed without a receipt. Don't request or reveal secrets.";
type Result<T> = std::result::Result<T, &'static str>;
type Socket = WebSocket<TcpStream>;

#[derive(Default)]
pub struct Session {
    profile: String,
    instance: String,
    id: String,
    api: Option<Uuid>,
    attached: bool,
}
#[derive(Clone, Default)]
pub struct Request {
    pub session: Arc<Mutex<Session>>,
    pub text: String,
    pub recover: bool,
    pub model: String,
    pub effort: String,
}

pub struct Prompt {
    pub approval: bool,
    pub label: String,
    pub answer: mpsc::SyncSender<String>,
}

#[derive(Deserialize)]
struct Connection {
    url: String,
    protocols: Vec<String>,
    endpoint: Endpoint,
}
#[derive(Deserialize)]
struct Endpoint {
    profile_id: String,
    instance_id: String,
}

fn attach(start: bool, recover: bool) -> Result<Connection> {
    let mut cmd = Command::new("hermes");
    cmd.args(["gateway", "attach", "--json"])
        .env_remove("SCHOLARCAL_API_KEY")
        .env_remove("API_SERVER_KEY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if recover {
        cmd.arg("--recover");
    } else if start {
        cmd.arg("--start");
    }
    let mut child = cmd.spawn().map_err(|_| START)?;
    let pipe = child.stdout.take().ok_or(START)?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut buf = Vec::new();
        if pipe.take(65536).read_to_end(&mut buf).is_ok() {
            let _ = tx.send(buf);
        }
    });
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(START);
            }
        }
    }
    let data = rx.recv_timeout(Duration::from_secs(1)).map_err(|_| START)?;
    serde_json::from_slice(&data).map_err(|_| START)
}

fn dial(c: &Connection) -> Result<Socket> {
    let mut req = c.url.as_str().into_client_request().map_err(|_| INVALID)?;
    if req.uri().scheme_str() != Some("ws") || !c.protocols.iter().any(|p| p == "hermes-gateway-v1")
    {
        return Err(INVALID);
    }
    let host = req.uri().host().ok_or(INVALID)?;
    let ip = match host {
        "localhost" => std::net::IpAddr::from([127, 0, 0, 1]),
        _ => host.trim_matches(['[', ']']).parse().map_err(|_| INVALID)?,
    };
    if !ip.is_loopback() {
        return Err(INVALID);
    }
    let addr = SocketAddr::new(ip, req.uri().port_u16().unwrap_or(80));
    let io = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|_| START)?;
    io.set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| START)?;
    io.set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(|_| START)?;
    req.headers_mut().insert(
        "Sec-WebSocket-Protocol",
        c.protocols.join(", ").parse().map_err(|_| INVALID)?,
    );
    let (mut ws, reply) = tungstenite::client(req, io).map_err(|_| START)?;
    if reply
        .headers()
        .get("Sec-WebSocket-Protocol")
        .and_then(|s| s.to_str().ok())
        != Some("hermes-gateway-v1")
    {
        return Err(INVALID);
    }
    ws.set_config(|cfg| cfg.max_message_size = Some(8 * LIMIT));
    ws.get_ref()
        .set_read_timeout(Some(Duration::from_millis(125)))
        .map_err(|_| START)?;
    Ok(ws)
}
fn send(ws: &mut Socket, id: u64, method: &str, params: Value) -> Result<()> {
    ws.send(Message::text(
        json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}).to_string(),
    ))
    .map_err(|_| LOST)
}
fn read(ws: &mut Socket) -> Result<Option<Value>> {
    match ws.read() {
        Ok(Message::Text(t)) => serde_json::from_str(&t).map(Some).map_err(|_| INVALID),
        Ok(Message::Close(_)) => Err(LOST),
        Ok(_) => Ok(None),
        Err(tungstenite::Error::Io(e))
            if matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            Ok(None)
        }
        Err(_) => Err(LOST),
    }
}
fn rpc(ws: &mut Socket, id: u64, name: &str, params: Value) -> Result<Value> {
    send(ws, id, name, params)?;
    let end = Instant::now() + Duration::from_secs(25);
    while Instant::now() < end {
        if let Some(mut r) = read(ws)?
            && r["id"] == id
        {
            return r.get_mut("result").map(Value::take).ok_or(FAILED);
        }
    }
    Err(LOST)
}
fn open(session: &mut Session, c: &Connection) -> Result<(Socket, Value)> {
    if c.endpoint.profile_id.is_empty()
        || c.endpoint.instance_id.is_empty()
        || (!session.profile.is_empty() && session.profile != c.endpoint.profile_id)
    {
        return Err("Hermes profile changed. Start a new chat.");
    }
    let mut ws = dial(c)?;
    let desc = rpc(&mut ws, 1, "runtime.describe", json!({}))?;
    let contract = &desc["session_create"];
    let snapshot = if session.id.is_empty() {
        if !contract["sources"]
            .as_array()
            .is_some_and(|v| v.contains(&json!("tui")))
        {
            return Err(INVALID);
        }
        let supports = |k: &str| {
            contract["parameters"]
                .as_array()
                .is_some_and(|v| v.contains(&json!(k)))
        };
        let mut params = json!({"source":"tui"});
        if supports("request_id") {
            params["request_id"] = json!(Uuid::new_v4());
        }
        if supports("client") {
            params["client"] = json!({"name":"scholar","version":env!("CARGO_PKG_VERSION")});
        }
        rpc(&mut ws, 2, "session.create", params)?
    } else {
        rpc(
            &mut ws,
            2,
            "session.resume",
            json!({"session_id":session.id,"display_projection":true}),
        )?
    };
    let id = snapshot["session_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(INVALID)?;
    session.id = id.to_owned();
    session.profile = c.endpoint.profile_id.clone();
    session.instance = c.endpoint.instance_id.clone();
    Ok((ws, snapshot))
}

fn safe(raw: &str, secrets: &[&str], partial: bool) -> String {
    let mut out = raw.split('\n').map(clean).collect::<Vec<_>>().join("\n");
    for key in secrets.iter().copied().filter(|s| !s.is_empty()) {
        out = out.replace(key, "[redacted]");
        if partial {
            // Withhold a possible token prefix until the next frame disambiguates it.
            for (i, _) in key.char_indices().rev() {
                if i > 0 && out.ends_with(&key[..i]) {
                    out.truncate(out.len() - i);
                    break;
                }
            }
        }
    }
    out
}

struct Stream<'a> {
    turn: &'a Turn,
    tx: &'a mpsc::SyncSender<Update>,
    ui: &'a thread::Thread,
    secrets: Vec<String>,
    text: String,
    painted: Option<Instant>,
}
impl Stream<'_> {
    fn canceled(&self) -> bool {
        self.turn.cancel.load(Ordering::Acquire)
    }
    fn emit(&self, out: Outcome) -> Result<()> {
        self.tx
            .send((self.turn.tab, self.turn.id, Ok(out)))
            .map_err(|_| LOST)?;
        self.ui.unpark();
        Ok(())
    }
    fn scrub(&self, raw: &str, partial: bool) -> String {
        safe(
            raw,
            &self.secrets.iter().map(String::as_str).collect::<Vec<_>>(),
            partial,
        )
    }
    fn delta(&mut self, chunk: &str) -> Result<()> {
        if self.text.len() + chunk.len() > LIMIT {
            return Err("Hermes reply too long. Open the session in Hermes.");
        }
        self.text.push_str(chunk);
        if self
            .painted
            .is_none_or(|t| t.elapsed() >= Duration::from_millis(24))
        {
            self.painted = Some(Instant::now());
            let text = self.scrub(&self.text, true);
            self.emit(Outcome::Progress(format!("Coordinator  {text}")))?;
        }
        Ok(())
    }
    fn complete(&self) -> Outcome {
        let text = self.scrub(&self.text, false);
        Outcome::Coordinated(text)
    }
}

fn respond(
    ws: &mut Socket,
    stream: &Stream<'_>,
    session: &Session,
    data: &Value,
    approval: bool,
    id: u64,
) -> Result<()> {
    let prompt = data["prompt_id"].as_str().ok_or(INVALID)?;
    let generation = data["execution_generation"].as_u64().ok_or(INVALID)?;
    let choices = data["choices"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" / ")
        })
        .unwrap_or_default();
    let label = if approval {
        format!(
            "Approve once? {}\n{}\n{}",
            data["description"].as_str().unwrap_or(""),
            data["command"].as_str().unwrap_or(""),
            data.get("edit").map(Value::to_string).unwrap_or_default()
        )
    } else {
        format!("{}\n{}", data["question"].as_str().ok_or(INVALID)?, choices)
    };
    let (answer, rx) = mpsc::sync_channel(1);
    stream.emit(Outcome::Question(Prompt {
        approval,
        label: stream.scrub(&label, false),
        answer,
    }))?;
    let deadline =
        Instant::now() + Duration::from_secs(data["timeout_s"].as_u64().unwrap_or(300).min(600));
    loop {
        if stream.canceled() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err("Hermes prompt expired. Check the session before retrying.");
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(a) => {
                let mut params = json!({"session_id":session.id,"execution_generation":generation,"prompt_id":prompt});
                let method = if approval {
                    params["choice"] = json!(if a == "once" { "once" } else { "deny" });
                    "approval.respond"
                } else {
                    params["answer"] = json!(a);
                    "clarify.respond"
                };
                return send(ws, id, method, params);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(LOST),
            _ => {}
        }
    }
}

fn gateway(
    session: &mut Session,
    c: &Connection,
    req: &Request,
    stream: &mut Stream<'_>,
) -> Result<Outcome> {
    let (mut ws, snapshot) = open(session, c)?;
    stream.secrets.extend(
        c.protocols
            .iter()
            .filter(|s| *s != "hermes-gateway-v1")
            .cloned(),
    );
    stream.secrets.push(c.url.clone());
    let mut generation = snapshot["execution_generation"].as_u64().unwrap_or(0);
    let mut next_id = 4;
    if req.recover {
        if !snapshot["running"].as_bool().unwrap_or(false) {
            let last = snapshot["display_messages"]
                .as_array()
                .or_else(|| snapshot["messages"].as_array())
                .and_then(|rows| rows.iter().rev().find(|v| v["role"] == "assistant"))
                .and_then(|v| v["text"].as_str().or_else(|| v["content"].as_str()))
                .unwrap_or("");
            return Ok(Outcome::Text(
                format!("Hermes connected. {}", stream.scrub(last, false)),
                "session.resume".into(),
            ));
        }
        if let Some(prompts) = snapshot["prompts"].as_array() {
            for data in prompts {
                respond(
                    &mut ws,
                    stream,
                    session,
                    data,
                    data["kind"] == "approval",
                    next_id,
                )?;
                next_id += 1;
            }
        }
    } else {
        if snapshot["running"] == true {
            return Err("Hermes is still running. Use /recover to follow.");
        }
        let mut params = json!({"session_id":session.id,"input_id":Uuid::new_v4(),"text":req.text,
            "api_text":format!("{POLICY}\n\nUser request:\n{}",req.text)});
        if !req.model.is_empty() || !req.effort.is_empty() {
            let model = if req.model.is_empty() {
                snapshot["info"]["model"]
                    .as_str()
                    .ok_or("Choose a Hermes model before changing effort.")?
            } else {
                &req.model
            };
            params["model_override"] = json!({"model":model});
            if !req.effort.is_empty() {
                params["model_override"]["reasoning"] = json!(req.effort);
            }
        }
        if stream.canceled() {
            return Err(FAILED);
        }
        send(&mut ws, 3, "prompt.submit", params)?;
    }
    let mut idle = Instant::now();
    let mut admission = None;
    let mut segment = 0;
    let mut offset = 0;
    loop {
        if stream.canceled() {
            let _ = send(
                &mut ws,
                next_id,
                "session.interrupt",
                json!({"session_id":session.id,"execution_generation":generation}),
            );
            return Err(FAILED);
        }
        if idle.elapsed() > Duration::from_secs(300) {
            return Err(LOST);
        }
        let Some(frame) = read(&mut ws)? else {
            continue;
        };
        if frame.get("error").is_some_and(|e| !e.is_null()) {
            return Err(FAILED);
        }
        if frame["id"] == 3 {
            admission = frame["result"]["admission_id"].as_str().map(str::to_owned);
        }
        let event = &frame["params"];
        if frame["method"] != "event"
            || event["session_id"] != session.id
            || admission
                .as_deref()
                .zip(event["admission_id"].as_str())
                .is_some_and(|(a, b)| a != b)
        {
            continue;
        }
        if let Some(g) = event["execution_generation"].as_u64() {
            if g < generation {
                continue;
            }
            generation = g;
        }
        let data = &event["payload"];
        match event["type"].as_str().unwrap_or_default() {
            "message.delta" => {
                let part = data["segment"].as_u64().unwrap_or(segment);
                if part < segment {
                    continue;
                }
                if part != segment {
                    segment = part;
                    offset = 0;
                }
                let chunk = data["text"].as_str().unwrap_or("");
                if data["offset"].as_u64().is_some_and(|n| n < offset) {
                    continue;
                }
                offset += chunk.encode_utf16().count() as u64;
                stream.delta(chunk)?;
            }
            "message.interim" => {
                stream.emit(Outcome::Step(
                    "Hermes update".into(),
                    stream.scrub(data["text"].as_str().unwrap_or(&stream.text), false),
                ))?;
                stream.text.clear();
            }
            "tool.start" | "tool.complete" => {
                let name = stream.scrub(data["name"].as_str().unwrap_or("Tool"), false);
                let detail = stream.scrub(
                    data["summary"]
                        .as_str()
                        .or_else(|| data["preview"].as_str())
                        .unwrap_or(""),
                    false,
                );
                stream.emit(Outcome::Step(
                    format!("Hermes  {name}  {}", event["type"].as_str().unwrap_or("")),
                    detail,
                ))?;
            }
            "approval.request" | "clarify.request" => {
                respond(
                    &mut ws,
                    stream,
                    session,
                    data,
                    event["type"] == "approval.request",
                    next_id,
                )?;
                next_id += 1;
            }
            "message.complete" => {
                if matches!(data["status"].as_str(), Some("error" | "interrupted"))
                    || data["error"].is_string()
                {
                    return Err(FAILED);
                }
                if let Some(text) = data["text"].as_str().filter(|t| !t.is_empty()) {
                    stream.text = text.into()
                }
                return Ok(stream.complete());
            }
            "message.error" | "session.error" => return Err(FAILED),
            _ => {}
        }
        idle = Instant::now();
    }
}

fn api(url: &str, key: &str, id: Uuid, req: &Request, stream: &mut Stream<'_>) -> Result<Outcome> {
    if !req.model.is_empty() || !req.effort.is_empty() || req.recover {
        return Err(
            "API fallback uses Hermes defaults. Reset model and effort or reconnect the gateway.",
        );
    }
    stream.secrets.push(key.to_owned());
    let response=reqwest::blocking::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(300)).connect_timeout(Duration::from_secs(4)).build().map_err(|_|START)?
        .post(url).bearer_auth(key).header("X-Hermes-Session-Key",format!("scholar-{id}"))
        .json(&json!({"model":"hermes-agent","stream":true,"messages":[{"role":"system","content":POLICY},{"role":"user","content":req.text}]}))
        .send().map_err(|_|START)?;
    if !response.status().is_success() {
        return Err("Hermes API unavailable. Check API server access.");
    }
    let mut stopped = false;
    for line in BufReader::new(response.take((8 * LIMIT) as u64)).lines() {
        if stream.canceled() {
            return Err(FAILED);
        }
        let line = line.map_err(|_| LOST)?;
        let Some(data) = line.strip_prefix("data:") else {
            continue;
        };
        if data.trim() == "[DONE]" {
            return if stopped {
                Ok(stream.complete())
            } else {
                Err(LOST)
            };
        }
        let event: Value = serde_json::from_str(data).map_err(|_| INVALID)?;
        if event["error"].is_object() {
            return Err(FAILED);
        }
        let choice = &event["choices"][0];
        if let Some(chunk) = choice["delta"]["content"].as_str() {
            stream.delta(chunk)?;
        }
        match choice["finish_reason"].as_str() {
            Some("stop") => stopped = true,
            Some("length") => {
                stream.delta("\n[Iteration limit reached]")?;
                stopped = true;
            }
            Some(_) => return Err(FAILED),
            _ => {}
        }
    }
    Err(LOST)
}

fn run(req: &Request, demo: bool, stream: &mut Stream<'_>) -> Result<Outcome> {
    if demo {
        stream.emit(Outcome::Step(
            "Demo Coordinator".into(),
            "Local only. No connection to Hermes.".into(),
        ))?;
        return Ok(Outcome::Coordinated(
            if req.text.to_lowercase().contains("lane") {
                r#"{"scholar_action":"/lanes"}"#.into()
            } else {
                r#"{"scholar_action":"/free 90m"}"#.into()
            },
        ));
    }
    let mut session = req
        .session
        .try_lock()
        .map_err(|_| "Previous Hermes connection still closing. Try again.")?;
    if session.api.is_none() {
        let c = attach(!session.attached, req.recover);
        session.attached = true;
        match c {
            Ok(c) => return gateway(&mut session, &c, req, stream),
            Err(e)
                if !session.id.is_empty()
                    || req.recover
                    || env::var("API_SERVER_ENABLED").as_deref() != Ok("true") =>
            {
                return Err(e);
            }
            _ => {}
        }
    }
    let key = env::var("API_SERVER_KEY")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or(START)?;
    let id = *session.api.get_or_insert_with(Uuid::new_v4);
    stream.emit(Outcome::Step(
        "Hermes API fallback".into(),
        "Local SSE session. Interactive approvals require the gateway.".into(),
    ))?;
    api(
        "http://127.0.0.1:8642/v1/chat/completions",
        &key,
        id,
        req,
        stream,
    )
}

pub fn follow(turn: Turn, demo: bool, tx: mpsc::SyncSender<Update>, ui: thread::Thread) {
    let super::workers::Op::Coordinator(req) = &turn.op else {
        unreachable!()
    };
    let secrets = if demo {
        vec![]
    } else {
        ["SCHOLARCAL_API_KEY", "API_SERVER_KEY"]
            .iter()
            .filter_map(|k| env::var(k).ok())
            .collect()
    };
    let mut stream = Stream {
        turn: &turn,
        tx: &tx,
        ui: &ui,
        secrets,
        text: String::new(),
        painted: None,
    };
    let result = run(req, demo, &mut stream).map_err(Error::Action);
    let _ = tx.send((turn.tab, turn.id, result));
    ui.unpark();
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suggestion {
    scholar_action: String,
}
pub fn suggestion(text: &str) -> Option<String> {
    let s = serde_json::from_str::<Suggestion>(text)
        .ok()?
        .scholar_action;
    if s.len() > 8000 || s.chars().any(char::is_control) {
        return None;
    }
    let command = s.split_whitespace().next()?;
    (matches!(
        command,
        "/lanes"
            | "/jobs"
            | "/enable"
            | "/disable"
            | "/week"
            | "/today"
            | "/free"
            | "/add"
            | "/ask"
            | "/machine"
            | "/peer"
            | "/meet"
    ) || command.starts_with('@'))
    .then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::workers::Op;
    use std::sync::atomic::AtomicBool;
    use tungstenite::handshake::server::{Request as Handshake, Response};

    fn recv(ws: &mut Socket, method: &str) -> Value {
        let r: Value = serde_json::from_str(ws.read().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(r["method"], method);
        r
    }
    fn write(ws: &mut Socket, v: Value) {
        ws.send(Message::text(v.to_string())).unwrap()
    }
    fn turn() -> Turn {
        Turn {
            tab: 0,
            id: 1,
            op: Op::Today,
            check: false,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn gateway_contract_controls_isolation_and_reconnect() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            for i in 0..2 {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                #[allow(clippy::result_large_err)]
                let handshake = |req: &Handshake, mut response: Response| {
                    assert!(
                        req.headers()["Sec-WebSocket-Protocol"]
                            .to_str()
                            .unwrap()
                            .contains(&format!("ticket-{i}"))
                    );
                    response.headers_mut().insert(
                        "Sec-WebSocket-Protocol",
                        "hermes-gateway-v1".parse().unwrap(),
                    );
                    Ok(response)
                };
                let mut ws = tungstenite::accept_hdr(socket, handshake).unwrap();
                recv(&mut ws, "runtime.describe");
                write(
                    &mut ws,
                    json!({"id":1,"result":{"session_create":{"sources":["tui"],"parameters":["client","source","request_id"]}}}),
                );
                let r = recv(
                    &mut ws,
                    if i == 0 {
                        "session.create"
                    } else {
                        "session.resume"
                    },
                );
                if i == 0 {
                    assert_eq!(r["params"]["client"]["name"], "scholar");
                    assert_eq!(r["params"]["source"], "tui");
                    assert!(r["params"].get("provider").is_none());
                } else {
                    assert_eq!(r["params"]["session_id"], "ours");
                }
                write(
                    &mut ws,
                    json!({"id":2,"result":{"session_id":"ours","running":false,"execution_generation":4,"messages":[{"role":"assistant","content":"settled"}]}}),
                );
                if i != 0 {
                    continue;
                }
                let submit = recv(&mut ws, "prompt.submit");
                assert_eq!(submit["params"]["text"], "hello");
                assert_eq!(
                    submit["params"]["model_override"],
                    json!({"model":"chosen","reasoning":"medium"})
                );
                write(&mut ws, json!({"id":3,"result":{"admission_id":"one"}}));
                write(
                    &mut ws,
                    json!({"method":"event","params":{"session_id":"other","type":"message.delta","payload":{"text":"wrong"}}}),
                );
                let event = |kind: &str, payload: Value| json!({"method":"event","params":{"session_id":"ours","type":kind,"payload":payload}});
                write(
                    &mut ws,
                    event("message.delta", json!({"text":"Hi \u{1b}[3"})),
                );
                write(&mut ws, event("message.delta", json!({"text":"1mthere"})));
                for (name, field, value) in [
                    ("approval", "choice", "once"),
                    ("clarify", "answer", "Tuesday"),
                ] {
                    write(
                        &mut ws,
                        event(
                            &format!("{name}.request"),
                            json!({"command":"read status","question":"When?","prompt_id":name,"execution_generation":5}),
                        ),
                    );
                    let reply = recv(&mut ws, &format!("{name}.respond"));
                    assert_eq!(reply["params"][field], value);
                    assert_eq!(reply["params"]["prompt_id"], name);
                    assert_eq!(reply["params"]["execution_generation"], 5);
                }
                write(
                    &mut ws,
                    event("message.complete", json!({"status":"complete"})),
                );
            }
        });
        let (tx, rx) = mpsc::sync_channel(16);
        let ui = thread::current();
        let client = thread::spawn(move || {
            let turn = turn();
            let mut session = Session::default();
            for i in 0..2 {
                let connection = Connection {
                    url: format!("ws://{addr}/api/ws"),
                    protocols: vec!["hermes-gateway-v1".into(), format!("ticket-{i}")],
                    endpoint: Endpoint {
                        profile_id: "local".into(),
                        instance_id: "owner".into(),
                    },
                };
                let mut stream = Stream {
                    turn: &turn,
                    tx: &tx,
                    ui: &ui,
                    secrets: vec![],
                    painted: None,
                    text: String::new(),
                };
                let request = Request {
                    text: "hello".into(),
                    recover: i == 1,
                    model: "chosen".into(),
                    effort: "medium".into(),
                    ..Default::default()
                };
                match gateway(&mut session, &connection, &request, &mut stream).unwrap() {
                    Outcome::Coordinated(text) => assert_eq!(text, "Hi there"),
                    Outcome::Text(text, _) => assert!(text.ends_with("settled")),
                    _ => panic!(),
                }
            }
        });
        let mut count = 0;
        while let Ok((_, _, out)) = rx.recv_timeout(Duration::from_secs(6)) {
            if let Outcome::Question(p) = out.unwrap() {
                count += 1;
                p.answer
                    .send(if p.approval {
                        "once".into()
                    } else {
                        "Tuesday".into()
                    })
                    .unwrap()
            }
        }
        server.join().unwrap();
        client.join().unwrap();
        assert_eq!(count, 2);
    }

    #[test]
    fn local_sse_session_and_no_false_success() {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/chat/completions", server.server_addr());
        let id = Uuid::new_v4();
        let mock =
            thread::spawn(move || {
                for finish in ["stop", "cancelled"] {
                    let req = server
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap()
                        .unwrap();
                    assert_eq!(req.url(), "/v1/chat/completions");
                    assert!(
                        req.headers()
                            .iter()
                            .any(|h| h.field.equiv("X-Hermes-Session-Key")
                                && h.value.as_str() == format!("scholar-{id}"))
                    );
                    assert!(req.headers().iter().any(|h| h.field.equiv("Authorization")
                        && h.value.as_str().starts_with("Bearer ")));
                    let mut frames = String::new();
                    for choice in [
                        json!({"delta":{"content":"one"}}),
                        json!({"delta":{"content":" two"}}),
                        json!({"finish_reason":finish}),
                    ] {
                        frames += &format!("data: {}\r\n\r\n", json!({"choices":[choice]}));
                    }
                    frames += "data: [DONE]\n\n";
                    req.respond(tiny_http::Response::from_string(frames))
                        .unwrap()
                }
            });
        let (tx, _rx) = mpsc::sync_channel(8);
        let turn = turn();
        let mut stream = Stream {
            turn: &turn,
            tx: &tx,
            ui: &thread::current(),
            secrets: vec![],
            painted: None,
            text: String::new(),
        };
        let key = Uuid::new_v4().to_string();
        let run = |s: &mut Stream<'_>| api(&url, &key, id, &Request::default(), s);
        assert!(matches!(run(&mut stream),Ok(Outcome::Coordinated(t)) if t=="one two"));
        assert!(run(&mut stream).is_err());
        mock.join().unwrap();
        assert_eq!(safe(&key[..6], &[&key], true), "");
        assert_eq!(safe(&key, &[&key], false), "[redacted]");
    }
}
