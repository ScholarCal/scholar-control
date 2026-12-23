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
}
#[derive(Default)]
pub struct Chat {
    pub log: Vec<Entry>,
    pub target: String,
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
    pub fn destination(&self) -> &str {
        if self.target.is_empty() {
            "ScholarCal"
        } else {
            &self.target
        }
    }
    pub fn push(&mut self, text: String, detail: String) {
        self.log.push(Entry {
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
        let write = !check && !matches!(op, Op::Today | Op::Week | Op::Free(_));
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
        c.pending = Some(cancel);
        c.id += 1;
        c.started = Some(std::time::Instant::now());
        c.progress = "Working... Esc interrupt".into();
        c.review = None;
        c.focus = 0;
        c.scroll = 0;
        c.submitted = std::mem::take(&mut self.drafts[i]);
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
        if let Ok(Outcome::Progress(text)) = result {
            c.progress = text;
            return;
        }
        c.pending = None;
        c.progress.clear();
        let Some(op) = c.active.take() else { return };
        let elapsed = c.started.take().map_or(0, |t| t.elapsed().as_millis());
        let mut refresh = false;
        let mut restore = false;
        match result {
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
            Ok(Outcome::Assistant(a)) => {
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
                if a.stage.starts_with("propos") || status == "proposed" {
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
                    || matches!(
                        e,
                        Error::Network
                            | Error::BadResponse
                            | Error::InProgress
                            | Error::RateLimited
                            | Error::Http(500..)
                    )
                {
                    msg += "\nCheck Calendar or Jobs first. F5 reviews the same request. Replay may be uncertain.";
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
            c.retry = c.active.take();
            c.progress.clear();
            c.push(
                "May still be running. Check Jobs or Calendar.".into(),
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
            self.open(View::Lanes);
            return;
        }
        let (cmd, arg) = raw
            .split_once(char::is_whitespace)
            .map_or((raw, ""), |(a, b)| (a, b.trim()));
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
            _ if cmd.starts_with('@') || !c.target.is_empty() => {
                let (lane, body) = cmd
                    .strip_prefix('@')
                    .map_or((c.target.as_str(), raw), |l| (l, arg));
                if self.error.is_some() {
                    self.refresh();
                    return;
                }
                match Brief::new(lane, body, &self.board, self.demo) {
                    Ok(b) => Op::Lane(b),
                    Err(e) => {
                        self.message = e.into();
                        self.refresh();
                        return;
                    }
                }
            }
            _ => Op::Ask(Action::new(raw.into())),
        };
        if raw.chars().count() > 8000 {
            self.message = "Maximum 8,000 characters.".into();
            return;
        }
        match op {
            Op::Today | Op::Week | Op::Free(_) => self.submit(op, false),
            Op::Book(..) => self.submit(op, true),
            _ => c.review(op),
        }
    }
}
