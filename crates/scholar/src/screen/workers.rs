use super::{handoff::Brief, *};
use scholar_core::{Action, Assistant, EventRequest, Free, Moment, Window, proposal::Proposal};
use std::sync::Arc;
use uuid::Uuid;
#[derive(Clone)]
pub enum Op {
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
    Calendar(Job),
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
    Text(String, String),
    Review(Proposal),
    Assistant(Assistant),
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
                    Op::Ask(a) => self.ask_detailed(a).map(Outcome::Assistant),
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
fn execute<C: Service>(a: &mut Agenda<C>, t: &Turn) -> Result<Outcome> {
    if t.cancel.load(Ordering::Acquire) {
        return Err(Error::Action("Interrupted"));
    }
    let c = a.calendar();
    match &t.op {
        Op::Today | Op::Week => {
            let w = if matches!(t.op, Op::Today) {
                a.today()?
            } else {
                a.next_seven_days()?
            };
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
                "GET events".into(),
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
            let (start, end) = r.interval();
            let pad = chrono::Duration::days(7);
            let mut p = old.clone();
            p.merge(c.list_events(start - pad, end + pad)?, "Calendar", r);
            p.merge(c.busy(start - pad, end + pad)?, "Availability", r);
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
        if matches!(&job,Work::Chat(t) if matches!(t.op,Op::Lane(_))) {
            let Work::Chat(t) = job else { unreachable!() };
            if slots.fetch_add(1, Ordering::Relaxed) < 8 {
                let (slots, tx, ui) = (slots.clone(), tx.clone(), ui.clone());
                thread::spawn(move || {
                    follow(*t, demo, tx, ui);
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
