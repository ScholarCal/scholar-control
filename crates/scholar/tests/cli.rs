use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scholar"))
        .args(args)
        .output()
        .expect("could not launch scholar")
}

#[test]
fn help_lists_supported_options() {
    for args in [&[][..], &["--help"], &["-h"]] {
        let output = run(args);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let help = String::from_utf8(output.stdout).unwrap();
        for text in ["Usage: scholar", "--help", "--version"] {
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
