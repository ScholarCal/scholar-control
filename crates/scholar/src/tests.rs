use super::*;
use scholar_core::{Event, Moment, Usage, Window};
use serde_json::{Value, json};
use std::cell::Cell;

struct FakeRead<'a>(&'a Cell<bool>, bool);

impl Calendar for FakeRead<'_> {
    fn list_events(&self, _: Moment, _: Moment) -> scholar_core::Result<Window> {
        self.0.set(true);
        if self.1 {
            Ok(Window {
                truncated: true,
                connected_partial: true,
                events: vec![],
            })
        } else {
            Err(Error::MissingScope("agent:read"))
        }
    }
    fn availability(&self, _: Moment, _: Moment) -> scholar_core::Result<Window> {
        unreachable!()
    }
    fn create_event(&mut self, _: &EventRequest, _: bool) -> scholar_core::Result<Event> {
        unreachable!()
    }
    fn usage(&self) -> scholar_core::Result<Usage> {
        unreachable!()
    }
}

#[test]
fn login_verifies_before_saving() {
    let read = Cell::new(false);
    let Err(error) = verify_and_save(FakeRead(&read, false), || panic!("unexpected save")) else {
        panic!()
    };
    assert_eq!(error.code, 3);
    assert!(error.render(false).contains("agent:read"));
    for json in [true, false] {
        read.set(false);
        let saved = Cell::new(false);
        let Ok(result) = verify_and_save(FakeRead(&read, true), || {
            assert!(read.get());
            saved.set(true);
            Ok(())
        }) else {
            panic!()
        };
        assert!(saved.get());
        let text = result.render(false, json);
        if json {
            assert_eq!(
                serde_json::from_str::<Value>(&text).unwrap(),
                json!({"demo":false,"saved":true})
            );
        } else {
            assert!(text.contains("saved in the system keychain"));
        }
    }
}

#[test]
fn empty_partial_results_keep_both_warnings() {
    for json in [true, false] {
        let Ok(output) = run_calendar(FakeRead(&Cell::new(false), true), Command::Next, json)
        else {
            panic!()
        };
        let text = output.render(false, json);
        if json {
            assert_eq!(
                serde_json::from_str::<Value>(&text).unwrap(),
                json!({
                    "event":null,"demo":false,"connected_partial":true,"truncated":true
                })
            );
        } else {
            assert!(text.contains("cut short") && text.contains("connected calendar is missing"));
        }
    }
}

#[test]
fn booking_errors_are_distinct() {
    for (error, code, detail) in [
        (Error::MissingScope("agent:write"), 3, "agent:write"),
        (Error::InProgress, 5, "still in progress"),
        (Error::EventGone, 6, "deleted"),
    ] {
        let failure = Failure::from(error);
        assert_eq!(failure.code, code);
        assert!(failure.render(false).contains(detail));
        let value: Value = serde_json::from_str(&failure.render(true)).unwrap();
        assert_eq!(value["code"], code);
        assert!(value["error"].as_str().unwrap().contains(detail));
    }
}
