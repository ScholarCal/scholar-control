use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scholar"))
        .args(args)
        .output()
        .expect("could not launch scholar")
}

#[test]
fn help_lists_supported_options() {
    for args in [&[][..], &["--demo"], &["--help"], &["-h"]] {
        let output = run(args);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let help = String::from_utf8(output.stdout).unwrap();
        for text in [
            "Usage: scholar",
            "--help",
            "--version",
            "full-screen week and agenda",
        ] {
            assert!(help.contains(text));
        }
    }
}

#[test]
fn version_matches_package() {
    for flag in ["--version", "-V"] {
        let output = run(&[flag]);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            concat!("scholar ", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn invalid_arguments_are_never_echoed() {
    for args in [&["unknown"][..], &["--version", "unknown"]] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("--help"));
        assert!(!error.contains("unknown"));
    }
}

use serde_json::{Value, json};

fn success(args: &[&str]) -> String {
    let output = run(args);
    assert!(output.status.success(), "{args:?}");
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

fn data(args: &[&str]) -> Value {
    serde_json::from_str(&success(args)).unwrap()
}

#[test]
fn login_text_json_and_rejected_input() {
    assert_eq!(success(&["login", "--demo"]), "Demo mode. No key saved.\n");
    assert_eq!(
        data(&["--demo", "login", "--json"]),
        json!({"demo":true,"saved":false})
    );
    for args in [
        &["login", "unexpected", "--json"][..],
        &["login", "--stdin", "--json"],
    ] {
        let out = run(args);
        assert!(out.stdout.is_empty());
        let error: Value = serde_json::from_slice(&out.stderr).unwrap();
        assert_eq!(error["code"], out.status.code().unwrap());
        assert!(!error.to_string().contains("unexpected"));
        assert_eq!(
            out.status.code(),
            Some(if args[1] == "--stdin" { 3 } else { 2 })
        );
    }
}

#[test]
fn today_and_week_text_and_json() {
    for (cmd, count) in [("today", 2), ("week", 6)] {
        let text = success(&[cmd, "--demo"]);
        assert_eq!(text.lines().count(), count);
        assert!(text.contains("Feed the animals"));
        let result = data(&["--json", cmd, "--demo"]);
        assert_eq!(result["events"].as_array().unwrap().len(), count);
        assert_eq!(result["events"][0]["title"], "Feed the animals");
        assert_eq!(result["truncated"], false);
        assert_eq!(result["connected_partial"], false);
        assert_eq!(result["demo"], true);
    }
}

#[test]
fn next_text_and_json() {
    let text = success(&["next", "--demo"]);
    assert!(text.starts_with("[demo] "));
    assert_eq!(text.lines().count(), 1);
    let result = data(&["next", "--demo", "--json"]);
    assert!(result["event"]["title"].is_string());
    assert!(result.get("events").is_none());
    assert_eq!(result["connected_partial"], false);
}

#[test]
fn add_text_and_json() {
    let text = success(&["--demo", "add", "Lab", "today", "2pm", "--yes"]);
    assert!(text.starts_with("[demo] Booked "));
    assert!(text.contains("02:00 PM - 03:00 PM"));
    let result = data(&[
        "--demo", "add", "Lab", "tue", "2pm", "--yes", "--force", "--json",
    ]);
    assert_eq!(result["event"]["title"], "Lab");
    assert!(
        result["event"]["start"]
            .as_str()
            .unwrap()
            .contains("T14:00")
    );
}

#[test]
fn conflict_requires_force_and_piped_add_requires_yes() {
    let mut args = vec!["--demo", "add", "Lab", "today", "17:00"];
    for flags in [&[][..], &["--force"], &["--json"]] {
        let out = run(&[args.as_slice(), flags].concat());
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8(out.stderr).unwrap().contains("--yes"));
    }
    args.push("--yes");
    let out = run(&args);
    assert_eq!(out.status.code(), Some(4));
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8(out.stderr)
            .unwrap()
            .contains("Feed the animals")
    );
    args.push("--json");
    let out = run(&args);
    let error: Value = serde_json::from_slice(&out.stderr).unwrap();
    assert_eq!(error["code"], 4);
    assert_eq!(error["conflicts"][0]["title"], "Feed the animals");
    args.push("--force");
    let booked = data(&args);
    assert_eq!(booked["conflicts"], error["conflicts"]);
    assert_eq!(booked["event"]["id"], "event 7");
}

#[cfg(unix)]
#[test]
fn local_clock_changes() {
    let add = |date: &str, time: &str| {
        Command::new(env!("CARGO_BIN_EXE_scholar"))
            .env("TZ", "America/New_York")
            .args(["--demo", "add", "Lab", date, time, "--yes", "--json"])
            .output()
            .unwrap()
    };
    let out = add("2026-03-08", "01:30");
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["event"]["start"], "2026-03-08T01:30:00-05:00");
    assert_eq!(result["event"]["end"], "2026-03-08T03:30:00-04:00");
    assert_eq!(add("2026-03-08", "02:30").status.code(), Some(2));
    assert_eq!(add("2026-11-01", "01:30").status.code(), Some(2));
}

#[test]
fn planning_demo_json_and_text() {
    let free = data(&["free", "--for", "90m", "--demo", "--json"]);
    assert_eq!(free["demo"], true);
    assert_eq!(free["connected_partial"], false);
    assert!(!free["slots"].as_array().unwrap().is_empty());
    assert!(success(&["free", "--for", "2h", "--demo"]).contains(" to "));
    let note = data(&["note", "Lab\n**Read**", "--demo", "--json"]);
    assert_eq!(note["note"]["title"], "Lab");
    assert!(success(&["note", "Lab", "--demo"]).contains("Saved note"));
    let plan = data(&["ask", "Study", "--yes", "--demo", "--json"]);
    assert_eq!(plan["status"], "completed");
    let id = plan["workflow_id"].as_str().unwrap();
    assert!(success(&["ask", "--yes", "Study", "--demo"]).contains(&format!("scholar undo {id}")));
    let undo = data(&["undo", id, "--yes", "--json", "--demo"]);
    assert_eq!(undo["workflow_id"], id);
    assert_eq!(undo["canceled_event_ids"], json!(["sample-event"]));
}

#[test]
fn planning_refusals_are_noninteractive() {
    for command in [
        &["ask", "Book lab"][..],
        &["undo", "00000000-0000-0000-0000-000000000001"],
    ] {
        for options in [&["--demo"][..], &["--demo", "--json"]] {
            let out = run(&[command, options].concat());
            assert_eq!(out.status.code(), Some(2));
            assert!(out.stdout.is_empty());
            assert!(String::from_utf8(out.stderr).unwrap().contains("--yes"));
        }
    }
    for args in [
        &["free", "--for", "0m"][..],
        &["free", "--for", "90"],
        &["note", "  "],
        &["ask", "--yes"],
        &["undo", "../events", "--yes"],
    ] {
        let out = run(&[args, &["--demo", "--json"]].concat());
        assert!(out.stdout.is_empty());
        assert_eq!(
            serde_json::from_slice::<Value>(&out.stderr).unwrap()["code"],
            2
        );
    }
}

#[test]
fn request_ids_are_validated_before_submission() {
    for command in [&["ask", "Study", "--yes"][..], &["note", "Study"]] {
        let args = [command, &["--demo", "--json", "--request-id"]].concat();
        assert_eq!(
            run(&[args.as_slice(), &["bad"]].concat()).status.code(),
            Some(2)
        );
        assert_eq!(
            data(&[args.as_slice(), &["00000000-0000-4000-8000-000000000001"]].concat())["demo"],
            true
        );
    }
}
