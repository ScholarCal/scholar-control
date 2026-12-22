use std::{env, process::ExitCode};

const HELP: &str = "ScholarCal terminal client

Usage: scholar [OPTIONS]

Options:
  -h, --help     Print help
  -V, --version  Print version";

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let first = args.next().unwrap_or_else(|| "--help".into());
    match (first.to_str(), args.next()) {
        (Some("--help" | "-h"), None) => println!("{HELP}"),
        (Some("--version" | "-V"), None) => println!("scholar {}", env!("CARGO_PKG_VERSION")),
        _ => {
            eprintln!("Invalid arguments. Run scholar --help for usage.");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
