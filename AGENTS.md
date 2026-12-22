# Working on ScholarCal Control

Keep the Python program working alongside the Rust workspace. Put CLI behavior
in `crates/scholar` and shared API code, models, and rules in `crates/scholar-core`.
Follow TRM-001 through TRM-011 in `docs/spec/terminal.md` in
`ethanrxla/smartcalendar`. Use a fake server for API tests. Never use the live
API in tests or put credentials in code, fixtures, logs, or command arguments.

Run these commands from the repository root with rustup and Python 3 installed.
The toolchain file selects stable Rust with rustfmt and Clippy.

```sh
cargo build --locked
cargo fmt --check
cargo clippy -- -D warnings
cargo test
python3 -m py_compile scholarcalcontrol.py
```

Use `python` if that is the Python 3 executable on Windows. Commit Cargo.lock
with dependency changes and pin GitHub Actions to full commit hashes.
