use super::*;
use scholar_core::{Action, Assistant, Free, Note, Undo};
use serde_json::{Value, json};
use uuid::Uuid;

pub enum Task {
    Free(u32),
    Note(Action),
    Ask(Action, bool),
    Undo(Uuid, bool),
}

pub fn parse(args: &[&str]) -> Result<Task> {
    let invalid = || Failure::usage(args::USAGE);
    let text = |s: &str, max| {
        if s.starts_with('-') || s.trim().is_empty() || s.encode_utf16().count() > max {
            Err(invalid())
        } else {
            Ok(s.to_owned())
        }
    };
    let (args, request_id) = match args {
        ["ask" | "note", .., "--request-id", id] => (
            &args[..args.len() - 2],
            Some(id.parse().map_err(|_| invalid())?),
        ),
        _ => (args, None),
    };
    let action = |body, max| -> Result<Action> {
        let body = text(body, max)?;
        Ok(match request_id {
            Some(id) => Action::with_request_id(body, id),
            None => Action::new(body),
        })
    };
    match args {
        ["free", "--for", duration] => {
            let (n, unit) = duration
                .strip_suffix('m')
                .map(|n| (n, 1))
                .or_else(|| duration.strip_suffix('h').map(|n| (n, 60)))
                .ok_or_else(invalid)?;
            let minutes = n
                .parse::<u32>()
                .ok()
                .and_then(|n| n.checked_mul(unit))
                .filter(|n| *n > 0)
                .ok_or_else(invalid)?;
            Ok(Task::Free(minutes))
        }
        ["note", body] => Ok(Task::Note(action(body, 1_000_000)?)),
        ["ask", s] | ["ask", s, "--yes"] | ["ask", "--yes", s] => {
            Ok(Task::Ask(action(s.trim(), 8000)?, args.len() == 3))
        }
        ["undo", id] | ["undo", id, "--yes"] | ["undo", "--yes", id] => Ok(Task::Undo(
            id.parse().map_err(|_| invalid())?,
            args.len() == 3,
        )),
        _ => Err(invalid()),
    }
}

impl Task {
    fn authorize(&self, interactive: bool, ask: impl FnOnce(&str) -> Result<()>) -> Result<Access> {
        let question = match self {
            Self::Free(_) => return Ok(Access::ReadOnly),
            Self::Note(_) | Self::Ask(_, true) | Self::Undo(_, true) => {
                return Ok(Access::ReadWrite);
            }
            _ if !interactive => {
                return Err(Failure::usage(
                    "Noninteractive ask and undo require --yes. Nothing sent.",
                ));
            }
            Self::Ask(message, false) => format!(
                "Plan requested: {:?}\nScholarCal may apply changes immediately. No server preview is available. Send this request?",
                message.message()
            ),
            Self::Undo(id, false) => format!("Cancel all events created by workflow {id}?"),
        };
        ask(&question).map_err(|_| Failure::new(7, "Canceled. Nothing sent."))?;
        Ok(Access::ReadWrite)
    }
}

pub fn run(task: Task, demo: bool, json: bool) -> Result<Output> {
    let interactive = !json && io::stdin().is_terminal() && io::stderr().is_terminal();
    let access = task.authorize(interactive, confirm)?;
    let report = match task {
        Task::Free(n) => Report::Free(if demo {
            DemoCalendar::new()?.free(n)?
        } else {
            LiveCalendar::new(Session::load(access)?)?.free(n)?
        }),
        Task::Note(action) => Report::Note(if demo {
            DemoCalendar::new()?.note(&action)?
        } else {
            LiveCalendar::new(Session::load(access)?)?.note(&action)?
        }),
        Task::Ask(action, _) => Report::Ask(if demo {
            DemoCalendar::new()?.ask(&action)?
        } else {
            LiveCalendar::new(Session::load(access)?)?.ask(&action)?
        }),
        Task::Undo(id, _) => Report::Undo(if demo {
            DemoCalendar::new()?.undo(id)?
        } else {
            LiveCalendar::new(Session::load(access)?)?.undo(id)?
        }),
    };
    Ok(Output::Planning(report))
}

pub enum Report {
    Free(Free),
    Note(Note),
    Ask(Assistant),
    Undo(Undo),
}

impl Report {
    pub fn json(self, demo: bool) -> Value {
        let mut value = match self {
            Self::Free(f) => json!(f),
            Self::Note(note) => json!({"note":note}),
            Self::Ask(plan) => json!(plan),
            Self::Undo(undo) => json!(undo),
        };
        value["demo"] = json!(demo);
        value
    }

    pub fn text(self, prefix: &str) -> String {
        let mut lines = Vec::new();
        match self {
            Self::Free(f) => {
                for slot in f.slots {
                    lines.push(format!(
                        "{} to {}",
                        slot.start.format("%a %F %T %:z"),
                        slot.end.format("%a %F %T %:z")
                    ));
                }
                if lines.is_empty() {
                    lines.push("No matching free time.".into())
                }
                if f.truncated {
                    lines.push(
                        "Warning: the event list was cut short. Free times may be wrong.".into(),
                    )
                }
                if f.connected_partial {
                    lines.push(
                        "Warning: a connected calendar is missing. Free times may be wrong.".into(),
                    )
                }
            }
            Self::Note(n) => lines.push(format!("Saved note [{}] {}", n.id, n.title)),
            Self::Ask(plan) => {
                lines.push(format!(
                    "Assistant stage: {}{}",
                    plan.stage,
                    plan.status
                        .as_ref()
                        .map(|s| format!(" ({s})"))
                        .unwrap_or_default()
                ));
                // Raw details are only useful when there is no answer in words. --json keeps them.
                if let Some(message) = plan.assistant_message.filter(|m| !m.trim().is_empty()) {
                    lines.push(message)
                } else {
                    let steps = plan.steps.unwrap_or_default();
                    lines.extend(plan.intent.iter().chain(&steps).map(Value::to_string));
                }
                if let Some(event) = plan.event_id {
                    lines.push(format!("Event: {event}"))
                }
                if let Some(id) = plan.workflow_id {
                    lines.push(format!("Workflow: {id}"));
                    if plan.status.as_deref() == Some("completed") {
                        lines.push(format!("Undo within seven days: scholar undo {id}"))
                    }
                }
            }
            Self::Undo(u) => lines.push(format!(
                "Workflow {} canceled events: {}",
                u.workflow_id,
                u.canceled_event_ids.join(", ")
            )),
        }
        format!("{prefix}{}", lines.join("\n"))
    }
}

#[test]
fn preview_precedes_consent() {
    let task = Task::Ask(Action::new("Schedule lab\nFriday".into()), false);
    let result = task.authorize(true, |q| {
        assert!(q.contains("Schedule lab\\nFriday") && q.contains("immediately"));
        Err(Failure::new(7, "no"))
    });
    assert_eq!(result.err().unwrap().code, 7);
    assert!(matches!(
        task.authorize(true, |_| Ok(())),
        Ok(Access::ReadWrite)
    ));
}

#[test]
fn ask_text_prefers_words_over_raw_details() {
    let text = |message: Option<&str>| {
        let plan = json!({"stage":"committed","status":null,"assistant_message":message,
            "workflow_id":null,"event_id":null,"steps":[{"action":"create_event"}],"intent":null});
        Report::Ask(serde_json::from_value(plan).unwrap()).text("")
    };
    let words = text(Some("Booked your lab review."));
    assert!(words.contains("Booked your lab review.") && !words.contains("create_event"));
    assert!(text(None).contains("create_event"));
}
