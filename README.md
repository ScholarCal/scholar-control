# Scholar Control

Control ScholarCal from your terminal. One Rust program, `scholar`, drives two things:

- **The ScholarCal API**: your calendar, free time, booking with conflict checks, notes and the scheduling assistant, using your own scoped API key.
- **The scholar coordinator** ([scholar-coordination](https://github.com/ScholarCal/scholar-coordination)): the lanes your coding agents run on, their usage and the job queue.

It is the terminal sibling of scholar-coordination: that repo coordinates the agents, this one is where you control ScholarCal and the coordinator from.

## What works today (on `main`)

```text
scholar                     full-screen view (week, agenda, assistant)
scholar login               save an API key
scholar today | week | next events, one per line
scholar free --for 90m      open times in your working hours
scholar add "Lab" tue 2pm   book it, after showing any conflict
scholar ask "..."           plan with the ScholarCal assistant (undo within 7 days)
scholar note "..."          write a note
scholar --demo              try it with invented events, no account
```

Every one-line command supports `--json`. The full list is in the [command reference](docs/commands.md).

Run it from the repository root with rustup installed:

```sh
cargo run --locked -p scholar -- --help
```

Create a key in ScholarCal under Settings → API Keys. Viewing needs `agent:read`; changing your calendar needs `agent:write`. You can also set `SCHOLARCAL_API_KEY`. Never commit a key or a `.env` file.

## In progress (draft pull requests)

The new terminal app is being built in stages. These parts are not on `main` yet:

- [Design spec](docs/tui.md) (#12): three panes like Maxwell, ScholarCal branding and the animated mascot.
- Shell and lanes (#13): sidebar, command palette, themes, and lane cards showing each agent lane's usage left and jobs, with enable/disable.
- Chat and scheduling: a chat with your own Hermes agent as the coordinator, scheduling cards with Confirm / Reschedule, sending work to a lane, keyboard shortcuts, live data only.
- Agents and A2A: message the agents on your own computers, send meeting requests to contacts, and message a trusted contact's paired agent.

## Python client

The original menu client is still here, written in Python with no packages to install.

- See today's events or the next 7 days
- Book an event, with a warning when it overlaps another one
- Try it without an account, using demonstration events
- Keep a local log of everything it books

Needs Python 3.9 or newer:

```bash
python3 scholarcalcontrol.py
```

Choose **1** to connect and paste your key, or set `SCHOLARCAL_API_KEY` / a `.env` file next to the program. Git ignores `.env` and the booking log. Never commit either one.

| Action | Request |
|---|---|
| View events | `GET /api/public/v1/calendar/availability` |
| Book an event | `POST /api/public/v1/events` |

The full API reference is at [scholarcal.com/docs/api](https://scholarcal.com/docs/api).

Design: one session object holds the key (Singleton). A calendar interface has a live and a demonstration version (Adapter). Bookings announce themselves to a terminal message and a log (Observer). Each menu choice is its own class (Command). The class diagram is in [docs](docs/ScholarCalControl_UML.svg).
