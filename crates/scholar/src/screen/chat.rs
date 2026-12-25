use super::{
    handoff::Brief,
    shell::*,
    state::{Job, Page},
    workers::*,
};
use chrono::Local;
use scholar_core::{Action, Error, proposal::Proposal};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use uuid::Uuid;
pub struct Entry {
    pub text: String,
    pub detail: String,
    pub open: bool,
    pub untrusted: bool,
}
#[derive(Default)]
pub struct Chat {
    pub agent: Option<scholar_core::Recipient>,
    pub thread: Option<Uuid>,
    pub log: Vec<Entry>,
    pub target: String,
    pub hermes: super::coordinator::Request,
    pub prompt: Option<super::coordinator::Prompt>,
    pub answer: String,
    pub suggested: Option<String>,
    pub excerpts: Vec<usize>,
    pub anchor: Option<(usize, String)>,
    pub focus: usize,
    pub scroll: usize,
    pub unread: usize,
    pub pending: Option<Arc<AtomicBool>>,
    pub id: usize,
    pub review: Option<Op>,
    pub retry: Option<Op>,
    pub active: Option<Op>,
    pub held: String,
    pub submitted: String,
    pub progress: String,
    pub workflow: Option<Uuid>,
    pub choice: usize,
    pub started: Option<std::time::Instant>,
    pub offset: usize,
    pub cursor: usize,
    pub selected: usize,
}
impl Chat {
    pub fn bind(&mut self, recipient: scholar_core::Recipient) {
        self.target = recipient.label();
        self.agent = Some(recipient);
        self.excerpts.clear();
        self.suggested = None;
    }
    pub fn destination(&self) -> &str {
        if self.target.is_empty() {
            "Coordinator"
        } else {
            &self.target
        }
    }
    pub fn push(&mut self, text: String, detail: String) {
        self.append(text, detail, false)
    }
    fn external(&mut self, text: String, detail: String) {
        self.append(text, detail, true)
    }
    fn append(&mut self, text: String, detail: String, untrusted: bool) {
        self.log.push(Entry {
            untrusted,
            text: format!("{}  {}", Local::now().format("%R"), text),
            detail,
            open: false,
        });
        self.selected = self.log.len() - 1;
    }
    pub fn review(&mut self, op: Op) {
        self.review = Some(op);
        self.choice = 0;
        self.offset = 0;
        self.focus = 0
    }
}
impl Shell {
    pub fn submit(&mut self, op: Op, check: bool) {
        let i = self.tab;
        let c = &mut self.chats[i];
        if c.pending.is_some() {
            self.message = "One turn is active. Draft held.".into();
            return;
        }
        let write = !check
            && !(self.demo && matches!(op, Op::Coordinator(_)))
            && !matches!(op, Op::Today | Op::Week | Op::Free(_) | Op::PeerThread(_));
        if write && self.readonly {
            self.message = "Read only. Enable writes in Settings.".into();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let t = Turn {
            tab: i,
            id: c.id + 1,
            op: op.clone(),
            cancel: cancel.clone(),
            check,
        };
        if !self
            .send
            .as_ref()
            .is_some_and(|s| s.try_send(Work::Chat(Box::new(t))).is_ok())
        {
            self.message = "Worker busy. Draft retained.".into();
            return;
        }
        c.anchor = None;
        c.suggested = None;
        if matches!(op, Op::Lane(_)) {
            c.excerpts.clear();
        }
        c.pending = Some(cancel);
        c.id += 1;
        c.started = Some(std::time::Instant::now());
        c.progress = "Working... Esc interrupt".into();
        c.review = None;
        c.focus = 0;
        c.scroll = 0;
        // F5 may retry the previous turn while the composer holds the
        // next message. The transcript must match the reviewed payload.
        let replay = match (&op, &c.retry) {
            (Op::Message(a), Some(Op::Message(b))) => a.message_id == b.message_id,
            (Op::Meeting(a), Some(Op::Meeting(b))) => a.idempotency_key == b.idempotency_key,
            _ => false,
        };
        if !replay || self.drafts[i] == c.submitted {
            c.submitted = std::mem::take(&mut self.drafts[i]);
        }
        if !check && !c.held.is_empty() {
            self.drafts[i] = std::mem::take(&mut c.held);
        }
        c.cursor = self.drafts[i].len();
        c.push(format!("YOU  {}", c.submitted), String::new());
        c.active = Some(op);
        c.retry = None;
    }
    pub fn update(&mut self, (i, id, result): Update) {
        let c = &mut self.chats[i];
        if id != c.id || c.pending.is_none() {
            return;
        }
        if let Ok(Outcome::Delivery(status, thread)) = result {
            if thread.is_some() {
                c.thread = thread;
            }
            c.progress = format!("{status}  ·  Esc stops following");
            return;
        }
        if let Ok(Outcome::Progress(text)) = result {
            c.progress = text;
            return;
        }
        if let Ok(Outcome::Step(label, detail)) = result {
            c.push(label, detail);
            return;
        }
        if let Ok(Outcome::Question(prompt)) = result {
            c.prompt = Some(prompt);
            c.answer.clear();
            c.focus = 0;
            c.offset = 0;
            if i != self.tab || self.view != View::Home {
                c.unread += 1;
            }
            return;
        }
        c.prompt = None;
        c.pending = None;
        c.progress.clear();
        let Some(op) = c.active.take() else { return };
        let elapsed = c.started.take().map_or(0, |t| t.elapsed().as_millis());
        let mut refresh = false;
        let mut restore = false;
        match result {
            Ok(Outcome::Answer(thread, text)) => {
                c.thread = Some(thread);
                // Never parse an agent answer as a Coordinator suggestion.
                c.external(text, format!("Thread {thread}"))
            }
            Ok(Outcome::History(text)) => c.external(text, String::new()),
            Ok(Outcome::Meeting(receipt)) => {
                restore =
                    receipt.starts_with("needs_clarification") || receipt.starts_with("not_sent");
                c.external(
                    format!("Meeting · {receipt}"),
                    format!("meeting-requests  {elapsed} ms"),
                )
            }
            Ok(Outcome::Coordinated(text)) => {
                c.suggested = super::coordinator::suggestion(&text);
                let answer = if let Some(ref s) = c.suggested {
                    format!("Suggested action  {s}\nF4 opens a draft for review.")
                } else {
                    text
                };
                c.push(
                    format!("Coordinator  {answer}"),
                    format!("Hermes  /  {elapsed} ms"),
                );
            }
            Ok(Outcome::Review(p)) => {
                if let Op::Book(r, _) = op {
                    if !self.drafts[i].is_empty() {
                        c.held = std::mem::take(&mut self.drafts[i]);
                    }
                    c.review(Op::Book(r, p));
                    if self.overlap
                        && let Some(Op::Book(_, p)) = &c.review
                    {
                        c.choice = p.clashes.len()
                    }
                    restore = true
                }
            }
            Ok(Outcome::Text(text, detail)) => {
                refresh = matches!(op, Op::Book(..) | Op::Undo(_));
                if matches!(op, Op::Undo(_)) {
                    c.workflow = None
                }
                c.push(text, format!("{detail}  /  {elapsed} ms"))
            }
            Ok(Outcome::Assistant(a, review)) => {
                let status = a.status.as_deref().unwrap_or("");
                let mut text = format!(
                    "ScholarCal  {} {}  {}",
                    a.stage,
                    status,
                    a.assistant_message.unwrap_or_default()
                );
                if let Some(e) = a.event_id {
                    text += &format!("\nEvent {e}")
                }
                if let Some(w) = a.workflow_id {
                    text += &format!("\nWorkflow {w}");
                    if status == "completed" {
                        c.workflow = Some(w);
                        text += "  /undo within seven days of creation"
                    }
                }
                if a.stage.contains("clarif") {
                    restore = true
                }
                if let Some(review) = review {
                    let (request, proposal) = *review;
                    text += "\nNot booked. Review a new personal event before sending.";
                    if !self.drafts[i].is_empty() {
                        c.held = std::mem::take(&mut self.drafts[i]);
                    }
                    self.drafts[i] = request.draft();
                    c.cursor = self.drafts[i].len();
                    c.review(Op::Book(request, proposal));
                    if self.overlap
                        && let Some(Op::Book(_, p)) = &c.review
                    {
                        c.choice = p.clashes.len();
                    }
                } else if a.stage == "conflict" {
                    text += "\nCheck Calendar and specify the exact time in /add only if unbooked. Review other changes in ScholarCal.";
                    restore = true;
                } else if a.stage.starts_with("propos")
                    || status == "proposed"
                    || a.stage == "batch_proposal"
                {
                    text += "\nProposal only. Check /week then /add for a new personal event. Review other changes in ScholarCal."
                }
                if status == "running" || a.stage == "running" {
                    text += "\nPending. Check Calendar before sending again."
                }
                refresh = status == "completed"
                    || matches!(
                        a.stage.as_str(),
                        "booked" | "completed" | "created" | "confirmed"
                    );
                c.push(
                    text,
                    format!(
                        "assistant/schedule  {elapsed} ms\n{}",
                        a.intent.unwrap_or_default()
                    ),
                );
                for step in a.steps.unwrap_or_default() {
                    c.push("ScholarCal step".into(), step.to_string())
                }
            }
            Err(e) => {
                refresh = matches!(
                    e,
                    Error::PartialUndo(..) | Error::Network | Error::BadResponse
                );
                let mut msg = e.to_string();
                if let Error::Conflict(rows) = &e {
                    for row in rows {
                        msg += &format!("\n{row}")
                    }
                    msg += "\nCheck Calendar. Supply the time in /add only if unbooked."
                }
                if matches!(op, Op::Lane(_) | Op::Today | Op::Week | Op::Free(_))
                    || matches!(op, Op::Message(_))
                        && matches!(
                            e,
                            Error::Http(_) | Error::MissingScope(_) | Error::InvalidKey
                        )
                    || matches!(
                        e,
                        Error::Network
                            | Error::BadResponse
                            | Error::InProgress
                            | Error::RateLimited
                            | Error::Http(500..)
                    )
                {
                    msg += if matches!(op, Op::PeerThread(_)) {
                        "\nF5 reviews the thread lookup."
                    } else if matches!(op, Op::Message(_) | Op::Meeting(_)) {
                        "\nF5 reviews the same request with its original ID."
                    } else {
                        "\nCheck Calendar or Jobs first. F5 reviews the same request. Replay may be uncertain."
                    };
                    c.retry = Some(op);
                }
                restore = true;
                c.push(msg, format!("{elapsed} ms"))
            }
            _ => unreachable!(),
        }
        if restore && self.drafts[i].is_empty() {
            self.drafts[i] = c.submitted.clone();
            c.cursor = self.drafts[i].len()
        }
        if refresh && matches!(self.calendar.page, Page::Browse) {
            self.calendar.job = Job::Load(self.calendar.first);
            self.calendar.page = Page::Loading
        }
        if i != self.tab || self.view != View::Home {
            c.unread += 1
        }
    }
    pub fn interrupt(&mut self) {
        let c = &mut self.chats[self.tab];
        if let Some(flag) = c.pending.take() {
            flag.store(true, Ordering::Release);
            c.prompt = None;
            c.answer.clear();
            c.retry = c
                .active
                .take()
                .filter(|op| !matches!(op, Op::Coordinator(_)));
            c.progress.clear();
            c.push(
                if matches!(c.retry, Some(Op::Message(_) | Op::Meeting(_))) {
                    "Stopped following. Delivery may continue. F5 reviews the original request."
                        .into()
                } else {
                    "May still be running. Check Jobs or Calendar.".into()
                },
                String::new(),
            );
            if self.drafts[self.tab].is_empty() {
                self.drafts[self.tab] = c.submitted.clone();
                c.cursor = c.submitted.len()
            }
        }
    }
    pub fn enter(&mut self) {
        let i = self.tab;
        let c = &mut self.chats[i];
        if c.pending.is_some() {
            self.message = "Waiting for reply. Draft held.".into();
            return;
        }
        if self.drafts[i] == c.submitted
            && let Some(op) = c.retry.clone()
        {
            c.review(op);
            return;
        }
        let raw = self.drafts[i].trim();
        if raw.contains("sc-")
            && raw
                .split_whitespace()
                .any(|word| word.starts_with("sc-") && word.len() > 12)
        {
            self.message = "Remove possible credentials before sending.".into();
            return;
        }
        if raw.is_empty() {
            if c.agent.is_some() {
                self.message = "Write a message first.".into();
                return;
            }
            self.open(View::Lanes);
            return;
        }
        if c.agent.is_some()
            || matches!(
                raw.split_whitespace().next(),
                Some("/machine" | "/peer" | "/meet")
            )
        {
            match super::agents::parse(raw, c.agent.clone(), c.thread) {
                Ok(Op::Message(req)) if c.agent.is_none() => {
                    // A routed message gets its own destination. Keep the
                    // originating Coordinator session and transcript intact.
                    self.drafts[i].clear();
                    c.cursor = 0;
                    if !c.log.is_empty() || !c.target.is_empty() {
                        self.new_draft(req.message.clone());
                    } else {
                        self.drafts[i] = req.message.clone();
                        c.cursor = self.drafts[i].len();
                    }
                    let chat = &mut self.chats[self.tab];
                    chat.bind(req.recipient.clone());
                    chat.review(Op::Message(req));
                }
                Ok(op) => c.review(op),
                Err(e) => self.message = e.to_string(),
            }
            return;
        }
        let (cmd, arg) = raw
            .split_once(char::is_whitespace)
            .map_or((raw, ""), |(a, b)| (a, b.trim()));
        if let Some(name) = raw
            .strip_prefix("@contact:")
            .or_else(|| raw.strip_prefix("/contact "))
        {
            if let Some(found) = self.contacts.iter().find(|n| n.eq_ignore_ascii_case(name)) {
                self.drafts[i] = format!("{found} ");
                c.cursor = self.drafts[i].len();
                c.target = "ScholarCal".into();
                self.message = "Contact name inserted only. Use ScholarCal for invitations.".into();
            } else {
                self.message = "Choose a name from SCHOLAR_CONTACTS.".into();
            }
            return;
        }
        if let Some(name) = cmd.strip_prefix('@')
            && self.contacts.iter().any(|n| n.eq_ignore_ascii_case(name))
        {
            self.message =
                format!("Choose @contact:{name} for a name or @lane:{name} for a worker.");
            return;
        }
        let op = match cmd {
            "/lanes" | "/jobs" => {
                let view = if cmd == "/jobs" {
                    View::Inbox
                } else {
                    View::Lanes
                };
                self.drafts[i].clear();
                c.cursor = 0;
                self.open(view);
                return;
            }
            "/enable" | "/disable" => {
                let Some(pos) = self.board.lanes.iter().position(|l| l.name == arg) else {
                    self.message = "Unknown lane. Refresh Lanes first.".into();
                    self.refresh();
                    return;
                };
                if self.board.lanes[pos].disabled != (cmd == "/enable") {
                    self.message = "Lane already in requested state.".into();
                    return;
                }
                self.selected = pos;
                self.open(View::Lanes);
                self.review();
                return;
            }
            "/thread" => match arg.parse() {
                Ok(id) => Op::PeerThread(id),
                Err(_) => {
                    self.message = "Use /thread THREAD_UUID".into();
                    return;
                }
            },
            "/recover" => Op::Coordinator(super::coordinator::Request {
                recover: true,
                ..c.hermes.clone()
            }),
            "/today" => Op::Today,
            "/week" => Op::Week,
            "/free" => match arg.trim_end_matches('m').parse() {
                Ok(n @ 1..=1440) => Op::Free(n),
                _ => {
                    self.message = "Use /free 90m".into();
                    return;
                }
            },
            "/undo" => match if arg.is_empty() {
                c.workflow
            } else {
                arg.parse().ok()
            } {
                Some(w) => Op::Undo(w),
                None => {
                    self.message = "Use /undo WORKFLOW_UUID".into();
                    return;
                }
            },
            "/add" if arg.is_empty() => {
                self.open(View::Calendar);
                return;
            }
            "/add" => {
                let (body, place) = arg.split_once(" | ").unwrap_or((arg, ""));
                let mut parts = body.splitn(4, ' ');
                let (Some(day), Some(time), Some(minutes), Some(title)) =
                    (parts.next(), parts.next(), parts.next(), parts.next())
                else {
                    self.message = "Use /add today 14:00 60 Lab prep | Room 2".into();
                    return;
                };
                match crate::args::parse(&[
                    "add",
                    title,
                    day,
                    time,
                    "--minutes",
                    minutes,
                    "--location",
                    place,
                ]) {
                    Ok(crate::args::Command::Add { request, .. }) => {
                        Op::Book(request, Proposal::default())
                    }
                    _ => {
                        self.message =
                            "Check title, date, unambiguous local time and minutes.".into();
                        return;
                    }
                }
            }
            "/ask" | "/note" if arg.is_empty() => {
                self.message = "Enter the message after the command.".into();
                return;
            }
            "/note" => Op::Note(Action::new(arg.into())),
            "/ask" => Op::Ask(Action::new(arg.into())),
            "/handoff" => {
                self.drafts[i] = format!("@{arg}");
                c.cursor = self.drafts[i].len();
                return;
            }
            _ if cmd.starts_with('/') => {
                self.message = "Unknown command. Type / for choices.".into();
                return;
            }
            _ if cmd.starts_with('@') || (!c.target.is_empty() && c.target != "ScholarCal") => {
                let (lane, body) = cmd.strip_prefix('@').map_or((c.target.as_str(), raw), |l| {
                    (l.strip_prefix("lane:").unwrap_or(l), arg)
                });
                if self.error.is_some() {
                    self.refresh();
                    return;
                }
                let mut brief = body.to_owned();
                for &index in &c.excerpts {
                    if let Some(entry) = c.log.get(index).filter(|e| !e.untrusted) {
                        brief.push_str("\n\nSelected excerpt\n");
                        brief.push_str(&entry.text);
                    }
                }
                match Brief::new(lane, &brief, &self.board, self.demo) {
                    Ok(b) => Op::Lane(b),
                    Err(e) => {
                        self.message = e.into();
                        self.refresh();
                        return;
                    }
                }
            }
            _ if c.target == "ScholarCal" => Op::Ask(Action::new(raw.into())),
            _ => Op::Coordinator(super::coordinator::Request {
                text: raw.into(),
                ..c.hermes.clone()
            }),
        };
        if raw.chars().count() > 8000 {
            self.message = "Maximum 8,000 characters.".into();
            return;
        }
        match op {
            Op::Today | Op::Week | Op::Free(_) | Op::PeerThread(_) | Op::Coordinator(_) => {
                self.submit(op, false)
            }
            Op::Book(..) => self.submit(op, true),
            _ => c.review(op),
        }
    }
}
