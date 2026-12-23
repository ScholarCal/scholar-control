# ScholarCal Control

A terminal client for [ScholarCal](https://scholarcal.com), written in Python with no packages to install.

- See today's events or the next 7 days
- Book an event, with a warning when it overlaps another one
- Try it without an account, using demonstration events
- Keep a local log of everything it books

## Run it

Needs Python 3.9 or newer.

```bash
python3 scholarcalcontrol.py
```

Choose **1** to connect. Create a key in ScholarCal under Settings → API Keys and paste it in. Viewing events needs `agent:read`; booking needs `agent:write`.

You can also set `SCHOLARCAL_API_KEY` as an environment variable, or put it in a `.env` file next to the program. Git ignores `.env` and the booking log. Never commit either one.

## API calls it makes

| Action | Request |
|---|---|
| View events | `GET /api/public/v1/calendar/availability` |
| Book an event | `POST /api/public/v1/events` |

The full reference is at [scholarcal.com/docs/api](https://scholarcal.com/docs/api).

## Design

One session object holds the key (Singleton). A calendar interface has a live and a demonstration version (Adapter). Bookings announce themselves to a terminal message and a log (Observer). Each menu choice is its own class (Command). The class diagram is in [docs](docs/ScholarCalControl_UML.svg).

## Rust terminal client

The Rust client currently supports help and version information. Use the
Python program above for calendar operations. With rustup installed, run
these commands from the repository root to build and try the client locally.

```sh
cargo run --locked -p scholar -- --help
cargo run --locked -p scholar -- --version
```

For the Rust one-line calendar commands, see the [command reference](docs/commands.md).

See the [proposed Rust workspace, lane controls and scheduling flow](docs/tui.md).
