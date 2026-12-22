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
use state::{Job, Page, Reply, State};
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
fn worker(demo: bool, jobs: mpsc::Receiver<Job>, replies: mpsc::Sender<Result<Reply>>) {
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

pub fn run(demo: bool) -> io::Result<()> {
    ctrlc::set_handler(|| INTERRUPTED.store(true, Ordering::Relaxed)).map_err(io::Error::other)?;
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        INTERRUPTED.store(true, Ordering::Relaxed);
        drop(Restore);
        previous(info);
    }));
    let _restore = Restore;
    terminal::enable_raw_mode()?;
    ACTIVE.store(true, Ordering::SeqCst);
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let (send, jobs) = mpsc::channel();
    let (replies, receive) = mpsc::channel();
    thread::Builder::new().spawn(move || worker(demo, jobs, replies))?;
    let color = std::env::var_os("NO_COLOR").is_none();
    let mut state = State::new(Local::now().date_naive());
    let mut pending = false;
    let mut dirty = true;
    while !matches!(state.page, Page::Quit) && !INTERRUPTED.load(Ordering::Relaxed) {
        if dirty {
            terminal.draw(|f| state.scroll = draw::view(f, &state, demo, color))?;
            dirty = false;
        }
        if matches!(state.page, Page::Loading) && !pending {
            send.send(state.job.clone())
                .map_err(|_| io::Error::other("worker stopped"))?;
            pending = true;
        }
        if pending {
            match receive.try_recv() {
                Ok(reply) => {
                    pending = false;
                    state.finish(reply);
                    dirty = true;
                    continue;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    return Err(io::Error::other("worker stopped"));
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(k) => state.key(k),
                Event::Resize(..) => {}
                _ => continue,
            }
            dirty = true;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
