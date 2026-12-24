use super::{shell::*, theme::*, *};
use crossterm::event::{KeyCode::*, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{backend::TestBackend, style::Color};
fn sample(mode: Mode) -> Shell {
    Shell::new(
        true,
        Theme { mode, day: false },
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap(),
        true,
    )
}
fn keys(s: &mut Shell, keys: &[event::KeyCode]) {
    for k in keys {
        s.key(KeyEvent::new(*k, KeyModifiers::NONE), false, false)
    }
}
fn palette(s: &mut Shell, q: &str) {
    s.key(
        KeyEvent::new(Char('k'), KeyModifiers::CONTROL),
        false,
        false,
    );
    for c in q.chars() {
        keys(s, &[Char(c)])
    }
    keys(s, &[Enter]);
}
fn render(s: &mut Shell, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| layout::draw(f, s)).unwrap();
    let b = t.backend().buffer();
    if s.theme.mode == Mode::Plain {
        assert!(
            b.content
                .iter()
                .all(|c| c.fg == Color::Reset && c.bg == Color::Reset)
        )
    }
    b.content
        .chunks(w as usize)
        .map(|row| {
            let text = row.iter().map(|c| c.symbol()).collect::<String>();
            format!("{}\n", text.trim_end())
        })
        .collect()
}
#[test]
fn snapshots() {
    for (w, h) in [(80, 24), (160, 45)] {
        let mut s = sample(Mode::Plain);
        for (name, v) in [("home", View::Home), ("lanes", View::Lanes)] {
            s.view = v;
            let text = render(&mut s, w, h);
            let path = format!("src/screen/snapshots/{name}-{w}.txt");
            if std::env::var_os("UPDATE_SCHOLAR_SNAPSHOTS").is_some() {
                std::fs::write(&path, &text).unwrap()
            }
            assert_eq!(text, std::fs::read_to_string(path).unwrap());
            s.theme.mode = Mode::Rgb;
            let dark = render(&mut s, w, h);
            s.theme.day = true;
            assert_eq!(dark.replace("Midnight", "Daylight"), render(&mut s, w, h));
            s.theme.day = false;
            s.theme.mode = Mode::Plain;
        }
    }
}

#[test]
fn picker_snapshots() {
    let mut s = sample(Mode::Plain);
    s.calendar.finish(Ok(Reply::Week(Default::default())));
    palette(&mut s, "choose calendars");
    assert_eq!(s.dialog, Dialog::Calendars);
    keys(&mut s, &[Down, Char(' ')]);
    for (w, h) in [(80, 24), (160, 45)] {
        let text = render(&mut s, w, h);
        let path = format!("src/screen/snapshots/picker-{w}.txt");
        if std::env::var_os("UPDATE_SCHOLAR_SNAPSHOTS").is_some() {
            std::fs::write(&path, &text).unwrap();
        }
        assert_eq!(text, std::fs::read_to_string(path).unwrap());
        assert!(!text.contains("Availability"));
        assert!(!text.contains("v Change"));
    }
}

#[test]
fn picker_filters_week_agenda_and_today_without_changing_scheduling_data() {
    let mut s = sample(Mode::Plain);
    let start = Local::now();
    s.calendar.first = start.date_naive();
    let event = |id: &str, title: &str| scholar_core::Event {
        id: title.into(),
        calendar_id: Some(id.into()),
        title: title.into(),
        start,
        end: start + chrono::Duration::hours(1),
    };
    let events = vec![
        event("personal", "Home task"),
        event("classes", "Exam review"),
    ];
    s.calendar.finish(Ok(Reply::Week(scholar_core::Window {
        events: events.clone(),
        ..Default::default()
    })));
    s.key(KeyEvent::new(Char('o'), KeyModifiers::CONTROL), true, false);
    let initial = render(&mut s, 160, 45);
    assert_eq!(initial.matches("Home task").count(), 2);
    assert_eq!(initial.matches("Exam review").count(), 2);
    let week = |n| format!("> {}  {n:>3}", start.format("%a %b %d"));
    assert!(initial.contains(&week(2)));
    keys(&mut s, &[Down, Char('c'), Char(' '), Esc]);
    assert_eq!(s.calendar.selected, 0);
    let filtered = render(&mut s, 160, 45);
    assert!(filtered.contains(&week(1)));
    assert!(filtered.contains("Calendars 2/3 (filtered)"));
    assert!(filtered.contains("TODAY (filtered)"));
    assert!(!filtered.contains("Home task"));
    assert_eq!(filtered.matches("Exam review").count(), 2);
    assert_eq!(s.calendar.window.events, events);

    keys(&mut s, &[Char('c'), Char('n'), Char(' ')]);
    assert!(render(&mut s, 80, 24).contains("Keep at least one"));
    keys(&mut s, &[Enter]);
    assert_eq!(s.calendar.events().next().unwrap().title, "Home task");
    assert!(render(&mut s, 132, 24).contains("Calendars 1/3 (filtered)"));
    keys(&mut s, &[Char('c'), Char('a'), Enter]);
    assert_eq!(s.calendar.events().count(), 2);
    assert!(!render(&mut s, 80, 24).contains("(filtered)"));
    s.readonly = false;
    keys(&mut s, &[Char('a'), Char('c')]);
    assert_eq!(s.dialog, Dialog::None);
    assert!(matches!(&s.calendar.page, Page::Edit(f) if f.fields[0] == "c"));
}
#[test]
fn animation_and_drawers() {
    assert_eq!(
        [0, 49, 50, 951, 2199, 2200, 99999].map(brand::frame),
        [0, 0, 1, 19, 43, 44, 44]
    );
    let mut s = sample(Mode::Rgb);
    assert_eq!(s.frame, 0);
    let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
    t.draw(|f| layout::draw(f, &mut s)).unwrap();
    assert_eq!(t.get_cursor_position().unwrap(), (4, 17).into());
    assert_eq!(t.backend().buffer()[(4, 17)].fg, Color::Rgb(120, 217, 255));
    assert!(
        t.backend()
            .buffer()
            .content
            .iter()
            .any(|c| c.symbol() == "▀")
    );
    assert_eq!(sample(Mode::Plain).frame, brand::STILL);
    assert!(render(&mut s, 131, 24).contains("Check lanes"));
    assert!(!render(&mut s, 131, 24).contains("codex-1"));
    assert!(render(&mut s, 132, 24).contains("codex-1"));
    keys(&mut s, &[Char('z'), F(2), Down, F(3), Esc]);
    assert_eq!(s.frame, brand::STILL);
    assert_eq!(s.pane, Pane::Main);
    assert_eq!(s.drafts[0], "z");
    s.theme.mode = Mode::Braille;
    s.drafts[0].clear();
    assert!(
        render(&mut s, 160, 45)
            .chars()
            .any(|c| ('\u{2801}'..='\u{28ff}').contains(&c))
    );
    for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
        s.key(
            KeyEvent::new_with_kind(Char('q'), KeyModifiers::NONE, kind),
            false,
            false,
        )
    }
    assert!(!s.quit);
}
#[test]
fn consent_and_selection() {
    let mut s = sample(Mode::Plain);
    palette(&mut s, "codex-1");
    keys(&mut s, &[Enter]);
    assert_eq!(s.dialog, Dialog::None);
    assert!(s.readonly);
    palette(&mut s, "settings");
    keys(&mut s, &[Enter]);
    palette(&mut s, "lanes");
    keys(&mut s, &[Enter, Char(' '), Enter]);
    assert_eq!(s.dialog, Dialog::Reason);
    keys(&mut s, &[Char('x'), Enter, Esc]);
    assert!(!s.board.lanes[0].disabled);
    keys(&mut s, &[Enter, Char('a'), Enter, Char('y')]);
    assert_eq!(s.board.lanes[0].reason, "a");
    keys(&mut s, &[Enter, Char('b'), Enter, Char('y')]);
    assert!(!s.board.lanes[0].disabled);
    assert!(s.activity[1].ends_with(": b"));
    assert!(s.request.is_none());
    s.demo = false;
    s.finish(
        hub::Request::Read,
        Ok(hub::Hub::Missing(hub::Step::Install, "/sample".into())),
    );
    keys(&mut s, &[Enter, Esc]);
    assert!(s.request.is_none());
    keys(&mut s, &[Enter, Char('y')]);
    assert!(matches!(
        s.request,
        Some(hub::Request::Setup(hub::Step::Install))
    ));
}
#[test]
fn capacity() {
    let mut lane = demo_lanes::sample().lanes.remove(0);
    for (left, expected) in [(9.9, "CAPPED"), (10., "CAPPED"), (10.01, "READY")] {
        lane.left[1] = Some(left);
        assert_eq!(lane.status(), expected);
    }
    lane.age = Some(61);
    assert_eq!(lane.status(), "STALE");
    lane.disabled = true;
    assert_eq!(lane.status(), "DISABLED");
    let data = serde_json::json!({"version":1,"stopped":false,"lanes":{"x":{"provider":"Codex","transport":"ssh","host":"desk","usage_cap":90,"max_in_flight":2}},"jobs":[{"lane":"x","status":"dispatching"},{"lane":"x","status":"queued_cont"},{"lane":"auto","status":"queued"}],"limits":{"x":{"at":100,"usedPercent":41}}});
    let parse = |v: &serde_json::Value| lanes::parse(&v.to_string(), None, 110.);
    let board = parse(&data).unwrap();
    let l = &board.lanes[0];
    assert_eq!(
        (board.auto, l.running, l.waiting, l.left),
        (1, 1, 1, [None, None, Some(59.)])
    );
    let legacy = lanes::parse(&data.to_string(), Some((&data.to_string(), false)), 110.).unwrap();
    assert_eq!(legacy.lanes, board.lanes);
    let mut data = data;
    data["limits"]["x"]["usedPercent"] = 101.into();
    assert_eq!(parse(&data).unwrap().lanes[0].status(), "UNKNOWN");
    data["limits"]["x"] =
        serde_json::json!({"at":108,"applicable":["weekly","5h"],"weekly_left":50});
    assert_eq!(parse(&data).unwrap().lanes[0].status(), "UNKNOWN");
    data["version"] = 2.into();
    assert!(parse(&data).is_err());
    assert!(lanes::parse("{", None, 0.).is_err());
    assert_eq!(lanes::clean("\x1b[31mabc\x1b[0m"), "abc");
}

#[test]
fn truecolor_frame_zero() {
    let mut s = sample(Mode::Rgb);
    let mut t = Terminal::new(TestBackend::new(80, 24)).unwrap();
    t.draw(|f| layout::draw(f, &mut s)).unwrap();
    let mut text = render(&mut s, 80, 24);
    // Record every non-canvas art sample to catch palette or alpha regressions.
    for y in 3..13 {
        for x in 12..32 {
            let cell = &t.backend().buffer()[(x, y)];
            if cell.symbol() != " " {
                text.push_str(&format!(
                    "{x},{y} {} {:?} {:?}\n",
                    cell.symbol(),
                    cell.fg,
                    cell.bg
                ));
            }
        }
    }
    let path = "src/screen/snapshots/home-rgb-80.txt";
    if std::env::var_os("UPDATE_SCHOLAR_SNAPSHOTS").is_some() {
        std::fs::write(path, &text).unwrap()
    }
    assert_eq!(text, std::fs::read_to_string(path).unwrap());
}
#[test]
fn stale_and_read_only() {
    let mut s = sample(Mode::Plain);
    s.demo = false;
    s.finish(hub::Request::Read, Err("Offline"));
    keys(&mut s, &[Enter]);
    assert_eq!(s.board.lanes.len(), 3);
    let text = render(&mut s, 80, 24);
    assert!(text.contains("STALE") && !text.contains("READY"));
    s.finish(
        hub::Request::Read,
        Ok(hub::Hub::Missing(hub::Step::Init, "/sample".into())),
    );
    s.request = None;
    keys(&mut s, &[Enter]);
    assert!(s.review.is_none() && s.request.is_none());
    assert!(render(&mut s, 80, 24).contains("Set up coordination"));
    let mut s = sample(Mode::Plain);
    s.calendar.page = Page::Browse;
    palette(&mut s, "calendar");
    keys(&mut s, &[Char('a')]);
    assert!(matches!(s.calendar.page, Page::Browse));
    s.readonly = false;
    keys(&mut s, &[Char('a'), Char('X'), F(2), Esc]);
    assert!(matches!(&s.calendar.page,Page::Edit(form) if form.fields[0]=="X"));
}

#[test]
fn chat_consent_interrupt_and_late_update() {
    use workers::*;
    let mut s = sample(Mode::Plain);
    let (tx, rx) = mpsc::sync_channel(4);
    s.send = Some(tx);
    s.paste("@codex-1 Review\nthis");
    keys(&mut s, &[Enter, Char('y')]);
    assert!(rx.try_recv().is_err());
    keys(&mut s, &[Esc]);
    assert_eq!(s.drafts[0], "@codex-1 Review\nthis");
    s.readonly = false;
    keys(&mut s, &[Enter, Char('y'), Enter]);
    let Work::Chat(t) = rx.try_recv().unwrap() else {
        panic!()
    };
    let Op::Lane(b) = &t.op else { panic!() };
    assert_eq!(b.prompt, "Review\nthis");
    assert!(rx.try_recv().is_err());
    s.paste("next draft");
    s.key(
        KeyEvent::new(Char('n'), KeyModifiers::CONTROL),
        false,
        false,
    );
    s.update((0, t.id, Ok(Outcome::Progress("partial".into()))));
    assert_eq!(s.chats[0].progress, "partial");
    assert!(s.chats[1].progress.is_empty());
    s.update((0, t.id, Ok(Outcome::Text("done".into(), "detail".into()))));
    assert_eq!(s.chats[0].unread, 1);
    assert_eq!(s.drafts[0], "next draft");
    s.paste("/week");
    keys(&mut s, &[Enter, Esc]);
    s.update((1, 1, Ok(Outcome::Text("late".into(), String::new()))));
    assert!(!render(&mut s, 80, 24).contains("late"));
    assert_eq!(s.drafts[1], "/week");
}
#[test]
fn demo_clash_journey() {
    let mut s = sample(Mode::Plain);
    s.readonly = false;
    let (tx, rx) = mpsc::sync_channel(4);
    s.send = Some(tx);
    let (a, _) = mpsc::sync_channel(1);
    let (b, updates) = mpsc::sync_channel(4);
    let ui = thread::current();
    thread::spawn(move || workers::worker(true, rx, a, b, mpsc::channel().0, ui));
    s.paste("/add today 16:30 330 Lab");
    keys(&mut s, &[Enter]);
    s.update(updates.recv_timeout(Duration::from_secs(2)).unwrap());
    let screen = render(&mut s, 80, 24);
    assert!(
        screen.contains("Clash 1 / 2") && screen.contains("Clash 2 / 2"),
        "{screen}"
    );
    for _ in 0..2 {
        keys(&mut s, &[Enter, Enter, Char('y')]);
        s.update(updates.recv_timeout(Duration::from_secs(2)).unwrap());
    }
    assert!(render(&mut s, 160, 45).contains("Booked"));
}
#[test]
fn chat_and_card_snapshots() {
    use chrono::TimeZone;
    use scholar_core::{EventRequest, proposal::Proposal};
    for (w, h) in [(80, 24), (160, 45)] {
        let mut s = sample(Mode::Plain);
        s.chats[0].log.push(chat::Entry {
            text: "10:10  YOU  Check sync tests".into(),
            detail: "Reviewed handoff".into(),
            open: false,
        });
        s.chats[0].progress = "Job R17  @codex-1  running\nChecking offline mode...".into();
        for name in ["chat", "proposal"] {
            if name == "proposal" {
                let start = Local
                    .with_ymd_and_hms(2026, 12, 23, 14, 0, 0)
                    .single()
                    .unwrap();
                let end = start + chrono::Duration::hours(1);
                let r = EventRequest::new("Lab prep".into(), start, end, None).unwrap();
                let mut p = Proposal::default();
                p.clashes.push((
                    scholar_core::Event {
                        calendar_id: None,
                        id: "1".into(),
                        title: "Office hours".into(),
                        start,
                        end,
                    },
                    "Calendar",
                ));
                s.chats[0].review(workers::Op::Book(r, p));
            }
            let text = render(&mut s, w, h).replace(
                &Local
                    .with_ymd_and_hms(2026, 12, 23, 14, 0, 0)
                    .single()
                    .unwrap()
                    .format("%:z")
                    .to_string(),
                "-05:00",
            );
            let path = format!("src/screen/snapshots/{name}-{w}.txt");
            if std::env::var_os("UPDATE_SCHOLAR_SNAPSHOTS").is_some() {
                std::fs::write(&path, &text).unwrap()
            }
            assert_eq!(text, std::fs::read_to_string(path).unwrap())
        }
    }
}

#[test]
fn shortcuts_from_every_pane_keep_drafts_and_show_in_help() {
    for pane in [Pane::Main, Pane::Nav, Pane::Side] {
        let mut s = sample(Mode::Plain);
        let ctrl = |s: &mut Shell, key| {
            s.pane = pane;
            s.key(KeyEvent::new(Char(key), KeyModifiers::CONTROL), true, false);
        };
        keys(&mut s, &[Char('?'), Char('1')]);
        assert_eq!(s.drafts[0], "?1");
        for (key, view) in [
            ('o', View::Calendar),
            ('l', View::Lanes),
            ('e', View::Inbox),
            ('g', View::Settings),
        ] {
            ctrl(&mut s, key);
            assert_eq!(s.view, view);
        }
        ctrl(&mut s, 't');
        assert!(s.theme.day);
        ctrl(&mut s, 'k');
        assert_eq!(s.dialog, Dialog::Search);
        keys(&mut s, &[Char('?'), Char('2')]);
        assert_eq!(s.input, "?2");
        keys(&mut s, &[Esc]);
        for n in 1..9 {
            ctrl(&mut s, 'n');
            assert_eq!(s.tab, n);
        }
        for n in 1..=9 {
            ctrl(&mut s, 'p');
            assert_eq!(s.dialog, Dialog::Jump);
            keys(&mut s, &[Char(char::from_digit(n, 10).unwrap())]);
            assert_eq!(s.tab, n as usize - 1);
            assert_eq!(s.view, View::Home);
        }
        keys(&mut s, &[F(2), Char('1'), F(3), Char('?')]);
        assert_eq!(s.tab, 0);
        assert_eq!(s.dialog, Dialog::Help);
        let help = render(&mut s, 80, 24);
        for hint in [
            "Ctrl+N",
            "Ctrl+K",
            "Ctrl+O",
            "Ctrl+L",
            "Ctrl+E",
            "Ctrl+G",
            "Ctrl+T",
            "Ctrl+P",
            "F1",
            "F2",
            "F3",
            "F5",
            "F6",
            "Choose calendars",
        ] {
            assert!(help.contains(hint), "{hint} missing");
        }
        keys(&mut s, &[Esc]);
        assert_eq!(s.pane, Pane::Side);
        keys(&mut s, &[Esc, F(1), F(1)]);
        assert_eq!(s.dialog, Dialog::None);
        assert_eq!(s.drafts[0], "?1");
        s.key(KeyEvent::new(F(6), KeyModifiers::NONE), true, false);
        assert_eq!(s.pane, Pane::Side);
    }
}

#[test]
fn sidebar_keeps_every_key_right_aligned_even_with_long_drafts() {
    let mut s = sample(Mode::Plain);
    for _ in 1..9 {
        s.key(KeyEvent::new(Char('n'), KeyModifiers::CONTROL), true, false);
    }
    s.drafts[0] = "long draft ".repeat(20);
    s.chats[0].unread = 2;
    let screen = render(&mut s, 160, 45);
    let has = |label: &str, hint: &str| {
        assert!(
            screen.lines().any(|row| {
                let left = row.chars().take(27).collect::<String>();
                left.contains(label) && left.ends_with(hint)
            }),
            "Missing {label} with {hint}"
        );
    };
    for (label, hint) in [
        ("New chat", "Ctrl+N"),
        ("Search", "Ctrl+K"),
        ("Calendar", "Ctrl+O"),
        ("Lanes", "Ctrl+L"),
        ("Jobs / Inbox", "Ctrl+E"),
        ("Settings", "Ctrl+G"),
        ("Theme", "Ctrl+T"),
    ] {
        has(label, hint);
    }
    for i in 1..=9 {
        has(&format!("Chat {i}"), &format!("Ctrl+P {i}"));
    }
    keys(&mut s, &[F(2)]);
    assert!(render(&mut s, 80, 24).contains("Ctrl+O"));
}

#[test]
fn coordinator_actions_prompts_and_selected_excerpts_are_explicit() {
    use workers::*;
    let mut s = sample(Mode::Plain);
    let (tx, rx) = mpsc::sync_channel(2);
    s.send = Some(tx);
    s.paste("find a break");
    keys(&mut s, &[Enter]);
    let Work::Chat(t) = rx.try_recv().unwrap() else {
        panic!()
    };
    assert!(matches!(t.op, Op::Coordinator(_)));
    let (answer, received) = mpsc::sync_channel(1);
    s.update((
        0,
        t.id,
        Ok(Outcome::Question(coordinator::Prompt {
            approval: true,
            label: "Review".into(),
            answer,
        })),
    ));
    keys(&mut s, &[Char('y')]);
    assert!(received.try_recv().is_err());
    keys(&mut s, &[Char('n')]);
    assert_eq!(received.try_recv().unwrap(), "deny");
    s.update((
        0,
        t.id,
        Ok(Outcome::Coordinated(
            r#"{"scholar_action":"/free 90m"}"#.into(),
        )),
    ));
    assert!(rx.try_recv().is_err());
    keys(&mut s, &[F(4)]);
    assert_eq!(s.drafts[0], "/free 90m");
    assert!(rx.try_recv().is_err());
    s.drafts[0].clear();
    s.contacts.push("codex-1".into());
    s.paste("@codex-1 inspect");
    keys(&mut s, &[Enter]);
    assert!(s.message.contains("@contact:"));
    s.drafts[0].clear();
    keys(&mut s, &[BackTab, Up, Char('x'), Esc]);
    s.paste("@lane:codex-1 inspect");
    keys(&mut s, &[Enter]);
    let Some(Op::Lane(b)) = &s.chats[0].review else {
        panic!()
    };
    assert!(b.prompt.contains("find a break"));
    assert!(!b.prompt.contains("90m"));
    assert!(rx.try_recv().is_err());
}

#[test]
fn stalled_and_streaming_frames_keep_a_long_chat_responsive() {
    use std::time::Instant;
    use workers::*;
    let samples = if cfg!(debug_assertions) { 10 } else { 1000 };
    for (w, h) in [(80, 24), (160, 45)] {
        for streaming in [false, true] {
            let mut s = sample(Mode::Plain);
            let (tx, rx) = mpsc::sync_channel(2);
            s.send = Some(tx);
            for n in 0..10_000 {
                s.chats[0].push(format!("Earlier response {n}"), String::new());
            }
            s.paste("/week");
            keys(&mut s, &[Enter]);
            // Withhold the final worker response throughout the input series.
            let Work::Chat(t) = rx.try_recv().unwrap() else {
                panic!()
            };
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            let mut times = Vec::new();
            for i in 0..samples {
                let start = Instant::now();
                if streaming {
                    s.update((0, t.id, Ok(Outcome::Progress(format!("progress {i}")))));
                }
                keys(&mut s, &[if i % 2 == 0 { Char('x') } else { Backspace }]);
                terminal.draw(|frame| layout::draw(frame, &mut s)).unwrap();
                times.push(start.elapsed().as_micros());
                assert_eq!(s.drafts[0].len(), 1 - i % 2);
            }
            times.sort_unstable();
            eprintln!(
                "{w}x{h} streaming={streaming} us p50={} p95={} worst={}",
                times[samples / 2 - 1],
                times[samples * 95 / 100 - 1],
                times[samples - 1]
            );
            keys(&mut s, &[PageUp]);
            let before = render(&mut s, w, h);
            s.update((0, t.id, Ok(Outcome::Progress("new tail".repeat(100)))));
            assert_eq!(render(&mut s, w, h), before);
            keys(&mut s, &[End, Esc]);
            assert!(t.cancel.load(Ordering::Acquire));
        }
    }
}
