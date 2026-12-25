use super::{chat::Chat, composer::rows, layout::line, shell::*, workers::*, *};
use crossterm::event::KeyCode::{self, *};
use ratatui::{Frame, layout::Rect};
use scholar_core::{AgentMessage, Contract, Device, MeetingRequest, Recipient};
use uuid::Uuid;

#[derive(Clone, Copy)]
pub enum Query {
    Machines,
    Contracts,
    Contract(Uuid),
}

pub enum Rows {
    Machines(Vec<Device>),
    Contracts(Vec<Contract>),
    Detail(Contract),
}

impl Query {
    pub fn load(self, api: &LiveCalendar) -> Result<Rows> {
        match self {
            Self::Machines => api.devices().map(Rows::Machines),
            Self::Contracts => api.list_contracts().map(Rows::Contracts),
            Self::Contract(id) => api.get_contract(id).map(Rows::Detail),
        }
    }

    fn sample(self) -> Rows {
        let example = Contract {
            id: Uuid::from_u128(1),
            state: "draft".into(),
            detail: "Review the workshop agenda\nDeliverable  A short list of suggested changes"
                .into(),
        };
        match self {
            Self::Machines => Rows::Machines(vec![
                Device {
                    id: "demo-laptop".into(),
                    name: "Laptop".into(),
                    online: true,
                    runtimes: vec!["codex".into(), "claude-code".into()],
                },
                Device {
                    id: "demo-desktop".into(),
                    name: "Desktop".into(),
                    online: false,
                    runtimes: vec!["codex".into()],
                },
            ]),
            Self::Contracts => Rows::Contracts(vec![example]),
            Self::Contract(_) => Rows::Detail(example),
        }
    }
}

struct Machine {
    id: String,
    name: String,
    online: bool,
    runtime: Option<String>,
}

#[derive(Default)]
pub struct Directory {
    machines: Vec<Machine>,
    contracts: Vec<Contract>,
    detail: Option<Contract>,
    selected: usize,
    scroll: usize,
    pending: Option<mpsc::Receiver<Result<Rows>>>,
    status: String,
}

impl Directory {
    fn finish(&mut self, result: Result<Rows>) {
        self.pending = None;
        self.status.clear();
        match result {
            Ok(Rows::Machines(devices)) => {
                for device in devices {
                    let add = |runtime| Machine {
                        id: device.id.clone(),
                        name: device.name.clone(),
                        online: device.online,
                        runtime,
                    };
                    if device.runtimes.is_empty() {
                        self.machines.push(add(None));
                    } else {
                        self.machines
                            .extend(device.runtimes.into_iter().map(|r| add(Some(r))));
                    }
                }
                if self.machines.is_empty() {
                    self.status = "No machines. Choose Add this computer in ScholarCal.".into();
                }
            }
            Ok(Rows::Contracts(contracts)) => {
                self.contracts = contracts;
                if self.contracts.is_empty() {
                    self.status = "No contracts.".into();
                }
            }
            Ok(Rows::Detail(detail)) => self.detail = Some(detail),
            Err(e) => self.status = e.to_string(),
        }
    }
}

impl Shell {
    pub fn load_agents(&mut self) {
        self.agents = Directory::default();
        self.query_agents(if self.view == View::Machines {
            Query::Machines
        } else {
            Query::Contracts
        });
    }

    fn query_agents(&mut self, query: Query) {
        let d = &mut self.agents;
        if self.demo {
            d.finish(Ok(query.sample()));
            return;
        }
        let (tx, rx) = mpsc::sync_channel(1);
        if self
            .send
            .as_ref()
            .is_some_and(|s| s.try_send(Work::Directory(query, tx)).is_ok())
        {
            d.pending = Some(rx);
            d.status = "Loading…".into();
        } else {
            d.status = "Worker busy. Press r to refresh.".into();
        }
    }

    pub fn read_agents(&mut self) -> bool {
        let d = &mut self.agents;
        let Some(rx) = &d.pending else { return false };
        match rx.try_recv() {
            Ok(result) => d.finish(result),
            Err(mpsc::TryRecvError::Disconnected) => {
                d.finish(Err(Error::Action("Worker stopped.")))
            }
            Err(mpsc::TryRecvError::Empty) => return false,
        }
        true
    }

    pub fn new_draft(&mut self, draft: String) {
        self.tab = self.chats.len();
        self.chats.push(Chat {
            cursor: draft.len(),
            ..Default::default()
        });
        self.drafts.push(draft);
        self.open(View::Home);
    }

    pub fn agent_key(&mut self, k: KeyCode) {
        let d = &mut self.agents;
        let machines = self.view == View::Machines;
        if d.detail.is_some() {
            match k {
                Up | PageUp => d.scroll = d.scroll.saturating_sub(1),
                Down | PageDown => d.scroll = d.scroll.saturating_add(1),
                Esc => {
                    d.detail = None;
                    d.scroll = 0;
                }
                _ => {}
            }
            return;
        }
        match k {
            Esc => self.open(View::Home),
            Up | BackTab => d.selected = d.selected.saturating_sub(1),
            Down | Tab => {
                let n = if machines {
                    d.machines.len()
                } else {
                    d.contracts.len()
                };
                d.selected = (d.selected + 1).min(n.saturating_sub(1));
            }
            Char('r') if d.pending.is_none() => self.load_agents(),
            Char('m') if !machines => self.new_draft("/meet ".into()),
            Enter if !machines => self.new_draft("/peer ".into()),
            Char('t') if !machines => self.new_draft("/thread ".into()),
            Char('c') if !machines && d.pending.is_none() => {
                if let Some(row) = d.contracts.get(d.selected) {
                    let id = row.id;
                    self.query_agents(Query::Contract(id));
                }
            }
            Enter => {
                let Some(machine) = d.machines.get(d.selected) else {
                    return;
                };
                let Some(runtime) = &machine.runtime else {
                    self.message = "No agent runtime advertised by this computer.".into();
                    return;
                };
                if runtime == "openrouter" {
                    self.message = "OpenRouter requires a model. Select another runtime.".into();
                    return;
                }
                let recipient = Recipient::Machine {
                    to: machine.id.clone(),
                    name: machine.name.clone(),
                    runtime: runtime.clone(),
                };
                self.new_draft(String::new());
                self.chats[self.tab].bind(recipient);
            }
            _ => {}
        }
    }
}

pub fn draw(f: &mut Frame, a: Rect, s: &mut Shell) {
    let d = &mut s.agents;
    let machines = s.view == View::Machines;
    let base = s.theme.base(false);
    let accent = s.theme.accent();
    if let Some(contract) = &d.detail {
        line(
            f,
            a,
            0,
            format!(
                " Contract · {}    Esc back    Up/Down scroll",
                contract.state
            ),
            accent,
        );
        line(
            f,
            a,
            1,
            format!(" {}    Untrusted text", contract.id),
            s.theme.muted(),
        );
        let lines = rows(&contract.detail, a.width as usize - 3);
        let count = a.height as usize - 3;
        d.scroll = d.scroll.min(lines.len().saturating_sub(count));
        for (i, text) in lines.iter().skip(d.scroll).take(count).enumerate() {
            line(f, a, i as u16 + 3, format!(" {text}"), base);
        }
        return;
    }
    let mut first = if machines {
        line(f, a, 0, " Your computers", accent);
        line(
            f,
            a,
            1,
            " Up/Down select    Enter open agent chat    r refresh",
            base,
        );
        3
    } else {
        line(f, a, 0, " Contacts / A2A", accent);
        line(
            f,
            a,
            1,
            " Enter  Message a paired agent    m  Request a meeting",
            base,
        );
        line(
            f,
            a,
            2,
            " Use a saved contact name or email address.",
            s.theme.muted(),
        );
        line(f, a, 3, " t  Read a peer thread by ID", base);
        line(f, a, 5, " Contracts · only the owner can send", accent);
        line(
            f,
            a,
            6,
            " Up/Down select    c read contract    r refresh",
            base,
        );
        8
    };
    if !d.status.is_empty() {
        for text in rows(&d.status, a.width as usize - 3) {
            line(f, a, first, format!(" {text}"), s.theme.muted());
            first += 1;
        }
    }
    let capacity = a.height.saturating_sub(first) as usize;
    let start = (d.selected + 1).saturating_sub(capacity);
    for offset in 0..capacity {
        let i = start + offset;
        let text = if machines {
            let Some(m) = d.machines.get(i) else { break };
            format!(
                "{:<8}  {:<14}  {}",
                if m.online { "online" } else { "offline" },
                m.runtime.as_deref().unwrap_or("no runtimes"),
                m.name
            )
        } else {
            let Some(c) = d.contracts.get(i) else { break };
            format!(
                "{:<12}  {}",
                c.state,
                c.detail.lines().next().unwrap_or_default()
            )
        };
        let selected = i == d.selected;
        line(
            f,
            a,
            first + offset as u16,
            format!("{} {text}", if selected { ">" } else { " " }),
            if selected { accent } else { base },
        );
    }
}

pub fn parse(raw: &str, agent: Option<Recipient>, thread_id: Option<Uuid>) -> Result<Op> {
    let (recipient, message) = if let Some(agent) = agent {
        (agent, raw)
    } else {
        let (cmd, args) = raw.split_once(char::is_whitespace).unwrap_or((raw, ""));
        let mut fields = args
            .splitn(
                if cmd == "/meet" {
                    5
                } else if cmd == "/machine" {
                    3
                } else {
                    2
                },
                '|',
            )
            .map(str::trim);
        let contact = fields.next().unwrap_or_default();
        if contact.is_empty() || contact.chars().any(char::is_control) {
            return Err(Error::Action("Enter a machine or saved contact."));
        }
        match cmd {
            "/meet" => {
                let duration_minutes = fields
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_default();
                let dates = fields.next().unwrap_or_default();
                let time = fields.next().unwrap_or_default();
                let req = MeetingRequest {
                    contact: contact.into(),
                    title: fields.next().unwrap_or_default().into(),
                    duration_minutes,
                    preferred_dates: if dates.is_empty() {
                        vec![]
                    } else {
                        dates.split(',').map(|d| d.trim().into()).collect()
                    },
                    exact_time: time.contains(':').then(|| time.into()),
                    preferred_time_of_day: (!time.is_empty() && !time.contains(':'))
                        .then(|| time.into()),
                    idempotency_key: Uuid::new_v4(),
                };
                req.validate()?;
                return Ok(Op::Meeting(req));
            }
            "/machine" => {
                let runtime = fields.next().unwrap_or_default();
                if !matches!(runtime, "codex" | "claude-code") {
                    return Err(Error::Action(
                        "Use /machine NAME | codex or claude-code | MESSAGE",
                    ));
                }
                (
                    Recipient::Machine {
                        to: contact.into(),
                        name: contact.into(),
                        runtime: runtime.into(),
                    },
                    fields.next().unwrap_or_default(),
                )
            }
            "/peer" => (
                Recipient::Peer(contact.into()),
                fields.next().unwrap_or_default(),
            ),
            _ => return Err(Error::Action("Unknown recipient.")),
        }
    };
    let req = AgentMessage {
        recipient,
        message: message.into(),
        message_id: Uuid::new_v4(),
        thread_id,
    };
    req.validate()?;
    Ok(Op::Message(req))
}

pub fn follow(t: Turn, demo: bool, tx: mpsc::SyncSender<Update>, ui: thread::Thread) {
    let send = |r| {
        let ok = tx.send((t.tab, t.id, r)).is_ok();
        ui.unpark();
        ok
    };
    let run = || -> Result<Outcome> {
        let cancelled = || t.cancel.load(Ordering::Acquire);
        let wait = |status: &str, thread| {
            if cancelled() || !send(Ok(Outcome::Delivery(status.to_string(), thread))) {
                return false;
            }
            thread::sleep(Duration::from_millis(if demo { 250 } else { 2000 }));
            !cancelled()
        };
        if demo {
            return Ok(match &t.op {
                Op::Message(m) => {
                    let id = m.thread_id.unwrap_or(m.message_id);
                    if !wait("queued", Some(id)) || !wait("delivered", Some(id)) {
                        return Err(Error::Action("Interrupted"));
                    }
                    Outcome::Answer(
                        id,
                        format!(
                            "{} answered · untrusted text\nThe sample agenda is ready.",
                            m.recipient.label()
                        ),
                    )
                }
                Op::PeerThread(_) => Outcome::History("Peer thread · untrusted text\nPeer · answered  Can we meet Friday?\nYour agent  Friday works.".into()),
                Op::Meeting(_) => {
                    Outcome::Meeting("sent · Waiting for the demo contact to reply.".into())
                }
                _ => unreachable!(),
            });
        }
        let api = LiveCalendar::new(Session::load(Access::ReadWrite)?)?;
        if cancelled() {
            return Err(Error::Action("Interrupted"));
        }
        match &t.op {
            Op::Message(m) => api
                .message_agent(m, wait)
                .map(|(id, text)| Outcome::Answer(id, text)),
            Op::Meeting(m) => api.request_meeting(m).map(Outcome::Meeting),
            Op::PeerThread(id) => api.peer_thread(*id).map(Outcome::History),
            _ => unreachable!(),
        }
    };
    send(run());
}
