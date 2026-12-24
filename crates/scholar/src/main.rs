mod args;
mod output;
mod planning;
mod runner;
mod screen;

use args::Command;
use chrono::{Days, Local};
use output::{Failure, Output};
use scholar_core::{
    Access, Agenda, Calendar, DemoCalendar, Error, EventRequest, LiveCalendar, Session,
};
use std::{
    env,
    io::{self, IsTerminal, Write},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Failure>;

const HELP: &str = "ScholarCal terminal client

Usage: scholar [OPTIONS]

With no command, open the full-screen week and agenda in a terminal.

Options:
  -h, --help     Print help
  -V, --version  Print version
  --demo         Use temporary sample events
  --json         Noninteractive JSON output

Usage: scholar [OPTIONS] COMMAND

  login [--stdin]          Verify and save a key
  today | week | next      Local events or the next start within seven days
  free --for 90m           Find gaps in working hours
  note TEXT [--request-id UUID]    Save Markdown
  ask MESSAGE [--yes] [--request-id UUID]    May change the calendar immediately
  undo WORKFLOW_ID [--yes] Cancel workflow-created events within seven days
  add TITLE DAY TIME [--minutes N] [--location PLACE] [--yes] [--force]

Example: scholar add Lab tue 2pm
DAY is today, tomorrow, a weekday or YYYY-MM-DD. TIME also accepts HH:MM.
Duration defaults to 60 minutes. A conflict is shown and asked about.
--yes skips questions; it books over a conflict only with --force.";

fn login(stdin: bool, json: bool) -> Result<Output> {
    let mut key = String::new();
    let unreadable = |_| Failure::new(1, "Could not read the API key.");
    if !io::stdin().is_terminal() {
        if !stdin {
            return Err(Failure::usage("Use login --stdin for piped input."));
        }
        io::stdin().read_line(&mut key).map_err(unreadable)?;
    } else {
        if json || stdin {
            return Err(Failure::usage(
                "Pipe a key to login --stdin or use interactive login.",
            ));
        }
        key = rpassword::prompt_password("ScholarCal API key (hidden): ").map_err(unreadable)?;
    }
    let session = Session::default();
    session.connect(key.trim().into(), Access::ReadOnly)?;
    let calendar = LiveCalendar::new(session.clone())?;
    verify_and_save(calendar, || session.save())
}

fn verify_and_save(
    calendar: impl Calendar,
    save: impl FnOnce() -> scholar_core::Result<()>,
) -> Result<Output> {
    Agenda::new(calendar).today()?;
    save()?;
    Ok(Output::Login)
}

fn confirm(question: &str) -> Result<()> {
    let mut answer = String::new();
    let cancelled = || Failure::new(7, "Not booked.");
    write!(io::stderr(), "{question} [y/N] ").map_err(|_| cancelled())?;
    io::stdin()
        .read_line(&mut answer)
        .map_err(|_| cancelled())?;
    match answer.trim().to_ascii_lowercase().as_str() {
        "y" | "yes" => Ok(()),
        _ => Err(cancelled()),
    }
}

fn book(
    mut agenda: Agenda<impl Calendar>,
    request: EventRequest,
    yes: bool,
    force: bool,
    json: bool,
    mut ask: impl FnMut(&str) -> Result<()>,
) -> Result<Output> {
    if !yes {
        ask(&format!("Book {request}?"))?;
    }
    match agenda.schedule(&request, false) {
        // Scripts can't be asked, so with --yes only --force allows an overlap.
        Err(Error::Conflict(conflicts)) if force || !yes => {
            if !json {
                eprintln!("Time conflict:");
                for event in &conflicts {
                    eprintln!("{event}");
                }
            }
            if !yes {
                ask("Book over the conflict?")?;
            }
            Ok(Output::Booked(agenda.schedule(&request, true)?, conflicts))
        }
        other => Ok(Output::Booked(other?, vec![])),
    }
}

fn run_calendar(calendar: impl Calendar, command: Command, json: bool) -> Result<Output> {
    let agenda = Agenda::new(calendar);
    Ok(match command {
        Command::Today => Output::List(agenda.today()?, false),
        Command::Week => Output::List(agenda.next_seven_days()?, false),
        Command::Next => {
            let now = Local::now();
            let end = now
                .checked_add_days(Days::new(7))
                .unwrap_or(now + chrono::Duration::days(7));
            let mut window = agenda.calendar().list_events(now, end)?;
            window.events.retain(|e| e.start >= now && e.start < end);
            Output::List(window, true)
        }
        Command::Add {
            request,
            yes,
            force,
        } => return book(agenda, request, yes, force, json, confirm),
        _ => unreachable!(),
    })
}

fn run(args: &[&str], demo: bool, json: bool) -> Result<Output> {
    let command = args::parse(args)?;
    let access = match command {
        Command::Planning(action) => return planning::run(action, demo, json),
        Command::Help => return Ok(Output::Info(HELP)),
        Command::Version => {
            return Ok(Output::Info(concat!("scholar ", env!("CARGO_PKG_VERSION"))));
        }
        Command::Login { stdin } => {
            return if demo {
                Ok(Output::Login)
            } else {
                login(stdin, json)
            };
        }
        Command::Add { yes, .. } => {
            if !yes && (json || !io::stdin().is_terminal() || !io::stderr().is_terminal()) {
                return Err(Failure::usage(
                    "Noninteractive add requires --yes. Nothing booked.",
                ));
            }
            Access::ReadWrite
        }
        _ => Access::ReadOnly,
    };
    if demo {
        run_calendar(DemoCalendar::new()?, command, json)
    } else {
        run_calendar(LiveCalendar::new(Session::load(access)?)?, command, json)
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let json = args.iter().any(|arg| arg == "--json");
    let demo = args.iter().any(|arg| arg == "--demo");
    let words: Option<Vec<_>> = args
        .iter()
        .filter(|arg| *arg != "--json" && *arg != "--demo")
        .map(|arg| arg.to_str())
        .collect();
    if words.as_deref() == Some(&["setup", "coordination"]) && !json {
        if demo {
            println!("Demo: coordination setup skipped.");
            return ExitCode::SUCCESS;
        }
        return match screen::setup() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let still = words.as_deref() == Some(&["--no-anim"]);
    if (words.as_deref() == Some(&[]) || still)
        && !json
        && io::stdin().is_terminal()
        && io::stdout().is_terminal()
    {
        return match screen::run(demo, still) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => {
                eprintln!("Could not run the terminal view.");
                ExitCode::FAILURE
            }
        };
    }
    match words
        .ok_or_else(|| Failure::usage(args::USAGE))
        .and_then(|words| run(&words, demo, json))
    {
        Ok(output) => {
            println!("{}", output.render(demo, json));
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", error.render(json));
            ExitCode::from(error.code)
        }
    }
}

#[cfg(test)]
mod tests;
