use super::*;
use crossterm::event::{KeyCode as Key, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{backend::TestBackend, style::Color};
use scholar_core::{Event, Window};
use std::sync::Arc;

fn press(s: &mut State, key: Key) {
    s.key(KeyEvent::new(key, KeyModifiers::NONE));
}

fn screen(s: &State, color: bool) -> String {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| {
            draw::view(f, s, true, color);
        })
        .unwrap();
    let cells = terminal.backend().buffer().content();
    assert_eq!(cells.len(), 80 * 24);
    assert_eq!(
        cells
            .iter()
            .any(|c| c.fg != Color::Reset || c.bg != Color::Reset),
        color
    );
    cells
        .chunks(80)
        .map(|line| {
            let row: String = line.iter().map(|c| c.symbol()).collect();
            format!("{}\n", row.trim_end())
        })
        .collect()
}

fn fixture() -> State {
    let start = Local
        .with_ymd_and_hms(2026, 12, 22, 17, 0, 0)
        .single()
        .unwrap();
    let mut s = State::new(start.date_naive());
    s.finish(Ok(Reply::Week(Window {
        events: vec![Event {
            calendar_id: Some("personal".into()),
            title: "Study group".into(),
            id: "one".into(),
            start,
            end: start + chrono::Duration::hours(1),
        }],
        truncated: true,
        connected_partial: true,
    })));
    s
}

fn review(s: &mut State) {
    press(s, Key::Char('a'));
    for key in [
        Key::Char('L'),
        Key::Char('a'),
        Key::Char('b'),
        Key::Tab,
        Key::Char('5'),
        Key::Char('p'),
        Key::Char('m'),
        Key::Enter,
    ] {
        press(s, key);
    }
    assert!(matches!(s.page, Page::Confirm));
}

#[test]
fn snapshots_80x24() {
    let mut s = fixture();
    let week = screen(&s, false);
    assert_eq!(week, screen(&s, true));
    assert_eq!(
        week,
        include_str!("snapshots/week.txt").replace("\r\n", "\n")
    );
    review(&mut s);
    press(&mut s, Key::Char('y'));
    s.finish(Err(Error::Conflict(s.window.events.clone())));
    let offset = s.window.events[0].start.format("%:z").to_string();
    let conflict = screen(&s, false).replace(&offset, "<zone>");
    assert_eq!(
        conflict,
        include_str!("snapshots/conflict.txt").replace("\r\n", "\n")
    );
    press(&mut s, Key::Char('n'));
    assert!(matches!(s.page, Page::Browse));
    s.finish(Ok(Reply::Week(Window::default())));
    assert_eq!(
        screen(&s, false),
        include_str!("snapshots/empty.txt").replace("\r\n", "\n")
    );
}

#[test]
fn navigation_and_interrupt_only_on_press() {
    let mut s = fixture();
    for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
        s.key(KeyEvent::new_with_kind(
            Key::Right,
            KeyModifiers::NONE,
            kind,
        ));
    }
    assert_eq!(s.day, 0);
    press(&mut s, Key::Right);
    assert!(screen(&s, false).contains("No events on this day"));
    press(&mut s, Key::Left);
    press(&mut s, Key::Enter);
    assert!(screen(&s, false).contains("60 minutes"));
    press(&mut s, Key::Esc);
    press(&mut s, Key::Char('a'));
    s.key(KeyEvent::new(Key::Char('c'), KeyModifiers::CONTROL));
    assert!(matches!(s.page, Page::Quit));
}

#[test]
fn booking_keeps_one_request_through_conflict_and_retry() {
    let mut agenda = Agenda::new(DemoCalendar::new().unwrap());
    let mut s = State::new(Local::now().date_naive());
    s.finish(perform(&mut agenda, s.job.clone()));
    review(&mut s);
    let Job::Book(original, false) = s.job.clone() else {
        panic!()
    };
    press(&mut s, Key::Char('y'));
    assert!(screen(&s, false).contains("Booking..."));
    s.finish(perform(&mut agenda, s.job.clone()));
    assert!(matches!(s.page, Page::Conflict(_)));
    press(&mut s, Key::Char('y'));
    // Simulate losing the response after the calendar accepted the booking.
    perform(&mut agenda, s.job.clone()).unwrap();
    s.finish(Err(Error::Network));
    press(&mut s, Key::Char('r'));
    let Job::Book(request, true) = &s.job else {
        panic!()
    };
    assert!(Arc::ptr_eq(&original, request));
    s.finish(perform(&mut agenda, s.job.clone()));
    assert!(matches!(s.job, Job::Load(_)));
    s.finish(perform(&mut agenda, s.job.clone()));
    assert_eq!(s.events().filter(|e| e.title == "Lab").count(), 1);
}

#[test]
fn errors_explain_retry_and_loading() {
    for (error, message) in [
        (Error::Network, "Could not reach"),
        (Error::RateLimited, "rate limit"),
        (Error::MissingScope("agent:read"), "agent:read"),
    ] {
        let mut s = fixture();
        s.finish(Err(error));
        let text = screen(&s, false);
        assert!(text.contains(message) && text.contains("r retry"));
        press(&mut s, Key::Char('r'));
        assert!(screen(&s, false).contains("Loading week"));
    }
}
