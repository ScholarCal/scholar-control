# Scholar Control

**Coordinate many AI agents, on many machines and accounts, from one terminal.**

Scholar Control (`scholar`) is a Rust terminal app that puts three things in one place:

1. **Your coordinator agent.** Plug in the agent harness you already use, such as [Hermes](https://hermes-agent.nousresearch.com) or a Claude / Codex subscription. It plans the work and hands it out. It doesn't do the building itself.
2. **The lanes it coordinates** ([scholar-coordination](https://github.com/ScholarCal/scholar-coordination)). Every Codex, Claude and Gemini account on every computer you own is a lane. You see each lane's usage, send jobs, switch lanes on and off, and follow every job to its pull request.
3. **[ScholarCal](https://scholarcal.com).** Your calendar, scheduling assistant, notes and knowledge, plus agent-to-agent (A2A) scheduling with your contacts, through the ScholarCal API.

The value is the first two together. Several subscriptions on several machines act as one team, no account runs out mid-job, and you can see and control all of it from one screen.

> **Status.** The one-line commands and the basic full-screen view are on `main`. The coordinator chat, lane panel and A2A screens are being built in draft pull requests and are marked "in progress" below.

## Screenshots

Live on a hub with five lanes (device names hidden). Home, with the lane panel on the right:

![Home: mascot, chat box and live lane panel](docs/images/home.png)

Calendar: the week and agenda, with each lane's job as an event next to your own schedule:

![Calendar: week list and agenda of agent jobs](docs/images/calendar.png)

Lanes: each account's usage left, running and waiting jobs, and the on/off switch:

![Lanes view with usage, status and disable action](docs/images/lanes.png)

Demo mode (`scholar --demo`, invented events and lanes). Reviewing a booking with two clashes, each with its own Confirm / Reschedule:

![Scheduling card with two clashes](docs/images/demo-schedule.png)

Keyboard shortcuts (`F1` or `?`). Every sidebar item also shows its key: Calendar Ctrl+O, Lanes Ctrl+L, Jobs Ctrl+E, Settings Ctrl+G, chats Ctrl+P then 1-9:

![Keyboard shortcuts overlay](docs/images/demo-shortcuts.png)

Press **Ctrl+O**, then **c** to show or hide calendars in the terminal. This leaves availability, reminders and the desktop robot unchanged.

## How it fits together

```text
            you
             |
   scholar (TUI + CLI) ---------------> ScholarCal API / MCP
             |                          calendar, assistant, notes, A2A, devices
             v
   coordinator agent (Hermes, or a Claude / Codex subscription)
             |  plans, writes briefs, reviews, merges
             v
   scholar-coordination runner -- usage gate --> lanes
             |                                    codex-1 @ Mac
             |                                    codex-3 @ PC
             |                                    gemini-a @ PC ...
             v
   draft PRs, ledger, calendar events, usage reports
```

## Set up your coordinator

The coordinator is the agent you talk to. It turns your requests into jobs, picks lanes and reviews what comes back. Pick one:

- **Hermes** (recommended). `scholar` connects to your own Hermes agent through its local gateway, the same agent with the same memory, skills and tools you already chat with on Discord or Telegram. Sessions started in `scholar` show up as normal Hermes sessions. Hermes's own model setting (for example a Claude subscription) is what runs the coordinator. *(In progress: chat pane.)*
- **A Claude subscription (Claude Code).** Install the scholar-coordination plugin: `claude plugin marketplace add ScholarCal/scholar-coordination`, then `claude plugin install scholar-coordination@ethanrxla`. Claude then works as coordinator only: planning, briefs, reviews and merges.
- **Codex or another harness.** Any agent that can run shell commands can coordinate with the `scholar-coordination` CLI (`npm i -g scholar-coordination`). Agents without a shell can use the ScholarCal MCP server.

Give the coordinator a ScholarCal key so it can put jobs on your calendar and reach your machines (Settings -> API Keys, scopes `agent:read` and `agent:write`).

## How lane coordination works

Each **lane** is one provider account on one machine: `codex-1` on a Mac, `codex-3` on a PC, `gemini-a` on a server, and so on. Lanes live in a private `routing.json`, so the repo never sees account logins.

1. **Jobs.** The coordinator writes a job (repository, branch, brief) and enqueues it. A job can be pinned to a lane, or set to `auto` so the runner picks one. `after` makes a job wait for another one.
2. **Usage gate.** Before every dispatch the runner reads each lane's real usage: Codex 5-hour and weekly limits, Gemini `agy usage`, Claude transcripts. A lane at or over its cap gets nothing. A reading it can't get counts as full, and an unreachable machine counts as unavailable.
3. **Dispatch.** The job goes to the lane with the least load and the most quota left, over SSH (Tailscale works well) or through ScholarCal device agents on your computers.
4. **Work.** The worker follows the same contract on every model (`AGENTS.md` / `GEMINI.md`): build, test, open a draft PR, report `#N ready`, never merge. If it runs low on usage it stops with `CONTINUE NEEDED`, and the runner continues it later on the same lane.
5. **Review.** The coordinator reviews the PR and merges it. Workers never merge.
6. **Escalation.** A failed job moves up one tier: Gemini -> Codex -> another Codex account -> Claude.

Lanes can be switched off with a reason ("reserved for local work") and back on, from the CLI or from the lane panel.

## Tracking and usage

- **Lane panel.** Every lane shows its usage left (5-hour and weekly), jobs running and waiting, and whether it's ready, capped or switched off. *(In progress: lane panel.)*
- **Job tracking.** Each job is tracked from queued to running, continued, done or blocked, with the last report, the PR and why it's waiting.
- **Calendar.** Optionally, every dispatched job becomes an event on a ScholarCal calendar, so agent work sits next to your own schedule.
- **Ledger and usage reports.** Every worker session is written to `ledger.jsonl`. `scholar-coordination usage report --day YYYY-MM-DD` shows quota used per lane, exact Codex token counts, and the coordinator's own usage (including Hermes). It also estimates how much work moved off the coordinator onto cheaper accounts.

## ScholarCal API features

Using your own scoped key (`agent:read` to view, `agent:write` to change things):

- **Calendar:** events and calendars, including shared ones, with availability and free time. Booking shows conflicts first, retries are safe, and repeats are supported.
- **Scheduling assistant:** plan in plain words, confirm, and undo within 7 days.
- **Notes and knowledge:** write notes, and search and ask across your meetings, notes, events and email, with citations.
- **Agents on your computers:** message the Codex or Claude Code agent on any computer running the ScholarCal companion, and get its answer back. Approvals ask you before risky steps.
- **A2A with contacts:** your agent asks a contact's agent for a meeting, and the time is picked on both calendars. *(In progress: free-form messages to a trusted contact's agent.)*
- **MCP:** the same features as MCP tools, hosted at `scholarcal.com/api/mcp` or as the `@scholarcal/mcp` package.

Full API reference: [scholarcal.com/docs/api](https://scholarcal.com/docs/api).

## Commands on `main` today

```text
scholar                     full-screen view (week, agenda, assistant)
scholar login               save an API key
scholar today | week | next events, one per line
scholar free --for 90m      open times in your working hours
scholar add "Lab" tue 2pm   book it, after showing any conflict
scholar ask "..."           plan with the ScholarCal assistant
scholar undo WORKFLOW_ID    undo what the assistant booked (7 days)
scholar note "..."          write a note
scholar --demo              try it with invented events, no account
```

Every one-line command supports `--json`. Details are in the [command reference](docs/commands.md). To build and run with rustup:

```sh
cargo run --locked -p scholar -- --help
```

You can also set `SCHOLARCAL_API_KEY`. Never commit a key or a `.env` file.

## In progress (draft pull requests)

- [Design spec](docs/tui.md) (#12): three panes, ScholarCal branding and the animated mascot.
- Shell and lanes (#13): sidebar, command palette, themes, lane cards with usage and on/off switches.
- Coordinator chat: your Hermes agent as coordinator, scheduling cards with Confirm / Reschedule, sending work to lanes, keyboard shortcuts, live data only.
- Agents and A2A: chat with the agents on your own computers, meeting requests, and messages to a trusted contact's paired agent.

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

Design: one session object holds the key (Singleton). A calendar interface has a live and a demonstration version (Adapter). Bookings announce themselves to a terminal message and a log (Observer). Each menu choice is its own class (Command). The class diagram is in [docs](docs/ScholarCalControl_UML.svg).

Design spec for the full-screen workspace: [docs/tui.md](docs/tui.md).
