mod brand;
mod brand_frames;
mod demo_lanes;
mod hub;
mod inspector;
mod lanes;
mod layout;
mod palette;
mod shell;
mod sidebar;
mod theme;
pub use hub::setup;
mod draw;
mod state;

use chrono::{Days, Local, NaiveDate, TimeZone};
use crossterm::{
    cursor::Show,
    event::{self, Event},
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use scholar_core::{Access, Agenda, Calendar, DemoCalendar, Error, LiveCalendar, Result, Session};
#[cfg(test)]
use state::State;
use state::{Job, Page, Reply};
use std::{
    io, panic,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

fn perform<C: Calendar>(agenda: &mut Agenda<C>, job: Job) -> Result<Reply> {
    match job {
        Job::Load(first) => {
            let midnight = |date: NaiveDate| {
                Local
                    .from_local_datetime(&date.and_hms_opt(0, 0, 0).unwrap())
                    .earliest()
                    .ok_or(Error::InvalidEvent)
            };
            agenda
                .calendar()
                .list_events(midnight(first)?, midnight(first + Days::new(7))?)
                .map(Reply::Week)
        }
        Job::Book(request, force) => agenda.schedule(&request, force).map(Reply::Booked),
    }
}

// Agenda and Session contain Rc. Construct them on the worker and only pass data across.
fn worker(
    demo: bool,
    jobs: mpsc::Receiver<Job>,
    replies: mpsc::SyncSender<Result<Reply>>,
    ui: thread::Thread,
) {
    let mut sample = demo.then(|| DemoCalendar::new().map(Agenda::new));
    let mut writer = None;
    for job in jobs {
        let result = if let Some(sample) = &mut sample {
            match sample {
                Ok(agenda) => perform(agenda, job),
                Err(_) => Err(Error::InvalidEvent),
            }
        } else {
            match job {
                Job::Load(_) => Session::load(Access::ReadOnly)
                    .and_then(LiveCalendar::new)
                    .and_then(|calendar| perform(&mut Agenda::new(calendar), job)),
                Job::Book(..) => {
                    // Preserve the session's write denial after a 403. Reads stay independent.
                    let agenda = match &mut writer {
                        Some(agenda) => Ok(agenda),
                        None => Session::load(Access::ReadWrite)
                            .and_then(LiveCalendar::new)
                            .map(|calendar| writer.insert(Agenda::new(calendar))),
                    };
                    agenda.and_then(|agenda| perform(agenda, job))
                }
            }
        };
        if replies.send(result).is_err() {
            break;
        }
        ui.unpark();
    }
}

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        if ACTIVE.swap(false, Ordering::SeqCst) {
            let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
            let _ = terminal::disable_raw_mode();
        }
    }
}

pub fn run(demo: bool, still: bool) -> io::Result<()> {
    let owner = thread::current();
    ctrlc::set_handler(move || {
        INTERRUPTED.store(true, Ordering::Relaxed);
        owner.unpark()
    })
    .map_err(io::Error::other)?;
    let previous = panic::take_hook();
    let ui = thread::current();
    panic::set_hook(Box::new(move |info| {
        INTERRUPTED.store(true, Ordering::Relaxed);
        drop(Restore);
        ui.unpark();
        previous(info);
    }));
    let _restore = Restore;
    terminal::enable_raw_mode()?;
    ACTIVE.store(true, Ordering::SeqCst);
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    use std::time::Instant;
    let theme = theme::Theme::detect();
    let motion = !still
        && !["REDUCE_MOTION", "SCHOLAR_REDUCED_MOTION"]
            .iter()
            .any(|k| std::env::var_os(k).is_some());
    let mut s = shell::Shell::new(demo, theme, Local::now().date_naive(), motion);
    let mut size = terminal.size()?;
    if size.width < 80 || size.height < 24 {
        s.frame = brand::STILL;
    }
    let start = Instant::now();
    terminal.draw(|f| layout::draw(f, &mut s))?;
    let (send, jobs) = mpsc::sync_channel(1);
    let (replies, receive) = mpsc::sync_channel(1);
    let ui = thread::current();
    thread::Builder::new().spawn(move || worker(demo, jobs, replies, ui))?;
    let (requests, rx) = mpsc::sync_channel::<hub::Request>(1);
    let (results, done) = mpsc::sync_channel(1);
    let ui = thread::current();
    thread::Builder::new().spawn(move || {
        for op in rx {
            let result = hub::execute(op.clone());
            if results.send((op, result)).is_err() {
                break;
            }
            ui.unpark();
        }
    })?;
    let (events, input) = mpsc::sync_channel(64);
    let ui = thread::current();
    thread::Builder::new().spawn(move || {
        loop {
            let e = event::read();
            let failed = e.is_err();
            if events.send(e).is_err() {
                break;
            }
            ui.unpark();
            if failed {
                break;
            }
        }
    })?;
    let playing = std::sync::Arc::new(AtomicBool::new(s.frame != brand::STILL));
    if playing.load(Ordering::Relaxed) {
        let active = playing.clone();
        let ui = thread::current();
        thread::Builder::new().spawn(move || {
            for i in 1..=brand::STILL {
                thread::sleep(
                    Duration::from_millis(i as u64 * brand_frames::DELAY_MS)
                        .saturating_sub(start.elapsed()),
                );
                if !active.load(Ordering::Relaxed) {
                    break;
                }
                ui.unpark();
            }
        })?;
    }
    let mut pending = false;
    let mut next = Instant::now();
    let mut visible = false;
    while !s.quit && !INTERRUPTED.load(Ordering::Relaxed) {
        let mut dirty = false;
        for e in input.try_iter().take(32) {
            match e? {
                Event::Key(k) if k.kind == event::KeyEventKind::Press => {
                    s.key(k, size.width >= 132, size.width < 80 || size.height < 24)
                }
                Event::Resize(w, h) => {
                    size.width = w;
                    size.height = h;
                }
                _ => continue,
            }
            dirty = true;
            if s.quit {
                break;
            }
        }
        if s.quit {
            break;
        }
        if let Ok(reply) = receive.try_recv() {
            pending = false;
            s.calendar.finish(reply);
            dirty = true;
        }
        if let Ok((op, result)) = done.try_recv() {
            s.finish(op, result);
            next = Instant::now() + Duration::from_secs(5);
            dirty = true;
        }
        let show = s.visible(size.width >= 132);
        if !demo && show && (!visible || Instant::now() >= next) {
            s.refresh();
            next = Instant::now() + Duration::from_secs(5)
        }
        visible = show;
        if let Some(op) = s.request.take() {
            requests
                .try_send(op)
                .map_err(|_| io::Error::other("hub stopped"))?;
            s.busy = true;
            dirty = true;
        }
        if matches!(s.calendar.page, Page::Loading) && !pending {
            send.try_send(s.calendar.job.clone())
                .map_err(|_| io::Error::other("worker stopped"))?;
            pending = true;
        }
        if s.frame != brand::STILL {
            let frame = if size.width < 80 || size.height < 24 {
                brand::STILL
            } else {
                brand::frame(start.elapsed().as_millis() as u64)
            };
            dirty |= frame != s.frame;
            s.frame = frame;
        }
        if s.frame == brand::STILL {
            playing.store(false, Ordering::Relaxed)
        }
        if dirty {
            terminal.draw(|f| layout::draw(f, &mut s))?;
            continue;
        }
        if visible && !demo {
            thread::park_timeout(next.saturating_duration_since(Instant::now()))
        } else {
            thread::park()
        }
    }
    Ok(())
}
#[cfg(test)]
mod shell_tests;
#[cfg(test)]
mod tests;
