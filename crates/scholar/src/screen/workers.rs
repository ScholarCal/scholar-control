use super::{handoff::Brief, *};
use scholar_core::{Action, Assistant, EventRequest, Free, Moment, Window, proposal::Proposal};
use std::sync::Arc;
use uuid::Uuid;
#[derive(Clone)]
pub enum Op {
    Coordinator(coordinator::Request),
    Message(scholar_core::AgentMessage),
    Meeting(scholar_core::MeetingRequest),
    PeerThread(Uuid),
    Today,
    Week,
    Free(u32),
    Ask(Action),
    Note(Action),
    Undo(Uuid),
    Book(EventRequest, Proposal),
    Lane(Brief),
}
pub enum Work {
    Directory(
        super::agents::Query,
        mpsc::SyncSender<Result<super::agents::Rows>>,
    ),
    Calendar(Job),
    Devices(mpsc::SyncSender<std::collections::HashMap<String, String>>),
    Chat(Box<Turn>),
}
pub struct Turn {
    pub tab: usize,
    pub id: usize,
    pub op: Op,
    pub cancel: Arc<AtomicBool>,
    pub check: bool,
}
pub enum Outcome {
    Answer(Uuid, String),
    Delivery(String, Option<Uuid>),
    Meeting(String),
    History(String),
    Step(String, String),
    Question(coordinator::Prompt),
    Coordinated(String),
    Text(String, String),
    Review(Proposal),
    Assistant(Assistant, Option<Box<(EventRequest, Proposal)>>),
    Progress(String),
}
pub type Update = (usize, usize, Result<Outcome>);
trait Service: Calendar {
    fn gaps(&self, n: u32) -> Result<Free>;
    fn busy(&self, a: Moment, b: Moment) -> Result<Window>;
    fn action(&self, op: &Op) -> Result<Outcome>;
}
macro_rules! service {
    ($ty:ty,$busy:ident) => {
        impl Service for $ty {
            fn gaps(&self, n: u32) -> Result<Free> {
                self.free(n)
            }
            fn busy(&self, a: Moment, b: Moment) -> Result<Window> {
                self.$busy(a, b)
            }
            fn action(&self, op: &Op) -> Result<Outcome> {
                match op {
                    Op::Ask(a) => {
                        let result = self.review_schedule(a)?;
                        let mut assistant = result.assistant;
                        let detail = result
                            .conflicts
                            .iter()
                            .map(ToString::to_string)
                            .collect::<Vec<_>>()
                            .join("\n");
                        let mut review = None;
                        if let Some(r) = result.draft {
                            let mut proposal = Proposal::default();
                            proposal.merge(
                                Window {
                                    events: result.conflicts,
                                    ..Window::default()
                                },
                                "Assistant",
                                &r,
                            );
                            match check_calendar(self, &r, proposal) {
                                Ok(p) => review = Some(Box::new((r, p))),
                                Err(e) => {
                                    let msg = assistant.assistant_message.get_or_insert_default();
                                    msg.push_str(&format!("\nCould not check Calendar. {e}"));
                                }
                            }
                        }
                        if review.is_none() && !detail.is_empty() {
                            assistant
                                .assistant_message
                                .get_or_insert_default()
                                .push_str(&format!("\n{detail}"));
                        }
                        Ok(Outcome::Assistant(assistant, review))
                    }
                    Op::Note(a) => self
                        .note(a)
                        .map(|n| Outcome::Text(format!("Saved note {}", n.title), n.id)),
                    Op::Undo(id) => self.undo(*id).map(|u| {
                        Outcome::Text(
                            format!("Canceled [{}]", u.canceled_event_ids.join(", ")),
                            id.to_string(),
                        )
                    }),
                    _ => unreachable!(),
                }
            }
        }
    };
}
service!(LiveCalendar, connected);
service!(DemoCalendar, availability);
pub fn coverage(t: bool, p: bool) -> String {
    format!(
        "{}{}",
        if t { " TRUNCATED" } else { "" },
        if p { " CONNECTED PARTIAL" } else { "" }
    )
}
fn check_calendar(c: &impl Service, r: &EventRequest, mut p: Proposal) -> Result<Proposal> {
    let (start, end) = r.interval();
    let pad = chrono::Duration::days(7);
    let first = start.checked_sub_signed(pad).ok_or(Error::InvalidEvent)?;
    let last = end.checked_add_signed(pad).ok_or(Error::InvalidEvent)?;
    p.merge(c.list_events(first, last)?, "Calendar", r);
    p.merge(c.busy(first, last)?, "Availability", r);
    Ok(p)
}
fn execute<C: Service>(a: &mut Agenda<C>, t: &Turn) -> Result<Outcome> {
    if t.cancel.load(Ordering::Acquire) {
        return Err(Error::Action("Interrupted"));
    }
    let c = a.calendar();
    match &t.op {
        Op::Today | Op::Week => {
            let count = if matches!(t.op, Op::Today) { 1 } else { 7 };
            let today = Local::now().date_naive();
            let midnight = |d: NaiveDate| {
                Local
                    .from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
                    .earliest()
                    .ok_or(Error::InvalidEvent)
            };
            let w = c.agenda_events(midnight(today)?, midnight(today + Days::new(count))?)?;
            Ok(Outcome::Text(
                format!(
                    "{} events{}\n{}",
                    w.events.len(),
                    coverage(w.truncated, w.connected_partial),
                    w.events
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
                "Events + selected calendars".into(),
            ))
        }
        Op::Free(n) => {
            let f = c.gaps(*n)?;
            Ok(Outcome::Text(
                format!(
                    "{} openings{}\n{}",
                    f.slots.len(),
                    coverage(f.truncated, f.connected_partial),
                    f.slots
                        .iter()
                        .map(|s| format!(
                            "{} to {}",
                            s.start.format("%F %R %:z"),
                            s.end.format("%F %R %:z")
                        ))
                        .collect::<Vec<_>>()
                        .join("\n")
                ),
                "Working hours + connected availability".into(),
            ))
        }
        Op::Book(r, old) => {
            let mut p = check_calendar(c, r, old.clone())?;
            if t.check || !p.ready() || p.truncated != old.truncated || p.partial != old.partial {
                return Ok(Outcome::Review(p));
            }
            if t.cancel.load(Ordering::Acquire) {
                return Err(Error::Action("Interrupted"));
            }
            match a.schedule(r, p.force) {
                Ok(e) => Ok(Outcome::Text(
                    format!("Booked {e}"),
                    "Personal event. No workflow undo.".into(),
                )),
                Err(Error::Conflict(events)) => {
                    p.merge(
                        Window {
                            events,
                            ..Default::default()
                        },
                        "Server",
                        r,
                    );
                    p.force = true;
                    Ok(Outcome::Review(p))
                }
                Err(e) => Err(e),
            }
        }
        _ => c.action(&t.op),
    }
}
fn follow(t: Turn, demo: bool, tx: mpsc::SyncSender<Update>, ui: thread::Thread) {
    let Op::Lane(b) = &t.op else { unreachable!() };
    let send = |r| {
        let ok = tx.send((t.tab, t.id, r)).is_ok();
        ui.unpark();
        ok
    };
    let run = || -> std::result::Result<(), &'static str> {
        let mut follow = if demo {
            None
        } else {
            Some(crate::runner::Follow::enqueue(
                &hub::Client::here()?,
                b,
                &t.cancel,
            )?)
        };
        let mut last = String::new();
        for i in 0.. {
            if t.cancel.load(Ordering::Acquire) {
                break;
            }
            let (text, done) = if let Some(f) = &mut follow {
                f.read(b)?
            } else {
                (
                    format!(
                        "Job {} @{}  {}",
                        b.key,
                        b.lane,
                        match i {
                            0 => "queued",
                            1 => "running • Checking sample files",
                            _ => "done • The sample sync test passed.",
                        }
                    ),
                    i >= 2,
                )
            };
            if done {
                send(Ok(Outcome::Text(text, b.preview())));
                break;
            }
            if last != text {
                last = text.clone();
                if !send(Ok(Outcome::Progress(text))) {
                    break;
                }
            }
            thread::sleep(Duration::from_millis(500));
        }
        Ok(())
    };
    if let Err(e) = run() {
        send(Err(Error::Action(e)));
    }
}
pub fn worker(
    demo: bool,
    jobs: mpsc::Receiver<Work>,
    replies: mpsc::SyncSender<Result<Reply>>,
    tx: mpsc::SyncSender<Update>,
    ui: thread::Thread,
) {
    let mut sample = demo.then(|| DemoCalendar::new().map(Agenda::new));
    let mut live = None;
    let slots = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    for job in jobs {
        if let Work::Chat(t) = &job
            && t.cancel.load(Ordering::Acquire)
        {
            continue;
        }
        if let Work::Chat(t) = &job
            && matches!(
                t.op,
                Op::Lane(_)
                    | Op::Coordinator(_)
                    | Op::Message(_)
                    | Op::Meeting(_)
                    | Op::PeerThread(_)
            )
        {
            let Work::Chat(t) = job else { unreachable!() };
            if slots.fetch_add(1, Ordering::Relaxed) < 8 {
                let (slots, tx, ui) = (slots.clone(), tx.clone(), ui.clone());
                thread::spawn(move || {
                    if matches!(t.op, Op::Coordinator(_)) {
                        coordinator::follow(*t, demo, tx, ui);
                    } else if matches!(t.op, Op::Lane(_)) {
                        follow(*t, demo, tx, ui);
                    } else {
                        super::agents::follow(*t, demo, tx, ui);
                    }
                    slots.fetch_sub(1, Ordering::Relaxed);
                });
            } else {
                slots.fetch_sub(1, Ordering::Relaxed);
                let _ = tx.send((
                    t.tab,
                    t.id,
                    Err(Error::Action("Eight active jobs. Retry later.")),
                ));
                ui.unpark()
            }
            continue;
        }
        let mut get = || {
            if live.is_none() {
                live = Some(Agenda::new(LiveCalendar::new(Session::load(
                    Access::ReadWrite,
                )?)?))
            }
            Ok::<_, Error>(())
        };
        match job {
            Work::Directory(query, sender) => {
                let r = get().and_then(|_| query.load(live.as_ref().unwrap().calendar()));
                let _ = sender.try_send(r);
            }
            Work::Devices(sender) => {
                if !demo
                    && get().is_ok()
                    && let Ok(names) = live.as_ref().unwrap().calendar().device_names()
                {
                    let _ = sender.try_send(names);
                }
            }
            Work::Calendar(j) => {
                let r = match &mut sample {
                    Some(Ok(a)) => perform(a, j),
                    Some(Err(_)) => Err(Error::InvalidEvent),
                    None => get().and_then(|_| perform(live.as_mut().unwrap(), j)),
                };
                if replies.send(r).is_err() {
                    break;
                }
            }
            Work::Chat(t) => {
                let r = match &mut sample {
                    Some(Ok(a)) => execute(a, &t),
                    Some(Err(_)) => Err(Error::InvalidEvent),
                    None => get().and_then(|_| execute(live.as_mut().unwrap(), &t)),
                };
                if tx.send((t.tab, t.id, r)).is_err() {
                    break;
                }
            }
        }
        ui.unpark()
    }
}
