use crate::{Failure, Result};
use chrono::{Datelike, Days, Duration, Local, NaiveDate, NaiveTime, TimeZone, Weekday};
use scholar_core::EventRequest;

pub enum Command {
    Planning(crate::planning::Task),
    Help,
    Version,
    Login {
        stdin: bool,
    },
    Today,
    Week,
    Next,
    Add {
        request: EventRequest,
        yes: bool,
        force: bool,
    },
}

pub const USAGE: &str = "Invalid arguments. Run scholar --help for usage.";

// Never include argument values in diagnostics, even for malformed login commands.
pub fn parse(args: &[&str]) -> Result<Command> {
    let invalid = || Failure::usage(USAGE);
    Ok(match args {
        [] | ["--help" | "-h"] => Command::Help,
        ["--version" | "-V"] => Command::Version,
        ["login"] => Command::Login { stdin: false },
        ["login", "--stdin"] => Command::Login { stdin: true },
        ["free" | "note" | "ask" | "undo", ..] => Command::Planning(crate::planning::parse(args)?),
        ["today"] => Command::Today,
        ["week"] => Command::Week,
        ["next"] => Command::Next,
        ["add", rest @ ..] => {
            let mut words = vec![];
            let mut yes = false;
            let mut force = false;
            let mut minutes = None;
            let mut location = None;
            let mut iter = rest.iter().copied();
            while let Some(arg) = iter.next() {
                match arg {
                    "--yes" => yes = true,
                    "--force" => force = true,
                    "--minutes" if minutes.is_none() => {
                        minutes = Some(
                            iter.next()
                                .ok_or_else(invalid)?
                                .parse::<u32>()
                                .map_err(|_| invalid())?,
                        );
                    }
                    "--location" if location.is_none() => {
                        location = Some(
                            iter.next()
                                .filter(|v| !v.starts_with('-'))
                                .ok_or_else(invalid)?
                                .to_owned(),
                        );
                    }
                    _ if arg.starts_with('-') => return Err(invalid()),
                    _ => words.push(arg),
                }
            }
            let [title, day, clock] = words.as_slice() else {
                return Err(invalid());
            };
            let now = Local::now();
            let mut time = clock.to_ascii_lowercase();
            if !time.contains(':') && (time.ends_with("am") || time.ends_with("pm")) {
                time.insert_str(time.len() - 2, ":00");
            }
            let time = ["%H:%M", "%I:%M%p"]
                .iter()
                .find_map(|fmt| NaiveTime::parse_from_str(&time, fmt).ok())
                .ok_or_else(|| Failure::usage("Use HH:MM or a time like 2pm."))?;
            let date = match day.to_ascii_lowercase().as_str() {
                "today" => now.date_naive(),
                "tomorrow" => now.date_naive() + Days::new(1),
                name => {
                    if let Ok(weekday) = name.parse::<Weekday>() {
                        let days = weekday.days_since(now.weekday());
                        let days = if days == 0 && time < now.time() {
                            7
                        } else {
                            days
                        };
                        now.date_naive() + Days::new(days.into())
                    } else {
                        NaiveDate::parse_from_str(name, "%Y-%m-%d").map_err(|_| {
                            Failure::usage("Use today, tomorrow, a weekday or YYYY-MM-DD.")
                        })?
                    }
                }
            };
            let start = Local
                .from_local_datetime(&date.and_time(time))
                .single()
                .ok_or_else(|| {
                    Failure::usage("That local time is missing or ambiguous. Choose another time.")
                })?;
            let end = start
                .checked_add_signed(Duration::minutes(minutes.unwrap_or(60).into()))
                .ok_or_else(invalid)?;
            let request = EventRequest::new(title.trim().into(), start, end, location)?;
            Command::Add {
                request,
                yes,
                force,
            }
        }
        _ => return Err(invalid()),
    })
}
