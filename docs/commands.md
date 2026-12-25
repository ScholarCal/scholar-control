# Scholar one-line commands

Build with `cargo build --locked` and run `target/debug/scholar` from the repository root. These examples use `scholar` for the executable.

```sh
scholar --demo today
scholar --demo week --json
scholar --demo next
scholar --demo add "Lab" tue 2pm --minutes 90 --location "Hall A"
scholar --demo add "Study" today 17:00 --yes --force --json
```

Use `--demo` anywhere for a temporary calendar with invented events. It resets on each invocation. Demo login skips credential input and storage.

## Connect

Run `scholar login` and paste the key at the hidden prompt. For scripts, pipe one line from a secret manager to `scholar login --stdin`. Never put the key on the command line. Login checks today's events before saving to the system keychain. A nonempty `SCHOLARCAL_API_KEY` takes precedence over the saved key on subsequent commands.

Viewing and login use read-only access (`agent:read`). Only `add` loads read-write access and needs `agent:write`. The API cannot report scopes in advance. A 403 names the permission required for the attempted operation.

## View and book

- `today` lists events for the local calendar day. `week` covers today and the following six days.
- `next` shows the first event starting from now up to the same local time seven days ahead. It skips ongoing events. If the ending clock time is missing or ambiguous, the search spans 168 hours.
- `add TITLE DAY TIME [--minutes N] [--location PLACE] [--yes] [--force]` uses the computer's local time. DAY accepts today, tomorrow, a weekday such as tue (next occurrence including today if still ahead), or YYYY-MM-DD. TIME accepts 14:00, 2pm or 2:30pm. Choose a different start if a clock change skips or repeats it. Duration defaults to 60 elapsed minutes.

Interactive booking asks before submitting. If the time is taken, Scholar shows the conflicting events and asks again before booking over them with the same request. `--yes` skips both questions. Scripts and JSON mode require `--yes` to book and still require `--force` to override a conflict. Each new invocation is a separate booking intent. Check your calendar after an uncertain result before running the command again.

## Script contract

`--json` disables prompts. On success stdout contains one JSON object. On failure stdout is empty and stderr contains one JSON object. Each object ends with a newline. Use `login --stdin` with piped input for JSON login.

An event has string fields `id`, `title`, `start` and `end`. Times are RFC 3339 with local UTC offsets. All command successes include a boolean `demo`.

| Command | Other success fields |
| --- | --- |
| login | `saved` boolean |
| today, week | `events` array of events, `truncated` and `connected_partial` booleans |
| next | `event` object or null, `truncated` and `connected_partial` booleans |
| add | `event` object and `conflicts` array of events overridden |

A true `truncated` means the service cut the list short. A true `connected_partial` means a connected calendar was missing. Either flag means even an empty result may be incomplete. Help and version use only a `text` string.

Failures contain `code` (numeric exit status), `error` (human-readable string) and `conflicts` (event array, empty when unavailable). Branch on the code.

| Exit | Meaning |
| --- | --- |
| 0 | Success, including an empty view |
| 1 | I/O, network, rate limit or other service error |
| 2 | Invalid arguments, invalid event or required noninteractive option missing |
| 3 | Credential, permission or keychain failure |
| 4 | Scheduling conflict with `--yes` and without `--force` |
| 5 | Booking still in progress |
| 6 | Booking completed but the event was subsequently deleted |
| 7 | Confirmation declined or interrupted by end of input |

## Free time, notes and assistant requests

```sh
scholar free --for 90m
scholar note "Review chapter 4 before lab"
scholar ask "Schedule a 90-minute lab review tomorrow afternoon"
scholar undo WORKFLOW_ID
```

All four commands support `--demo` and `--json`. In this group, `free` uses
`agent:read`. The other three require `agent:write`. A known read-only session
blocks writes locally. The public API has no scope lookup for a newly loaded key.

- `free --for 90m` lists whole gaps of at least 90 minutes, starting no earlier
  than the next minute. Positive whole hours such as `2h` also work. The search
  covers today and the next six working-hour windows in the owner's time zone,
  including overnight hours. Missing settings default to 09:00–21:00 and the
  computer's time zone. Results display in computer-local time. The availability
  route only includes fully contained owner events. The query adds a week on
  each side, so very long events spanning those boundaries can still be missed.
  If either coverage flag is true, even an empty result may be wrong.
- `note TEXT` saves Markdown immediately. Its first nonblank line supplies the
  title, up to the service's 300 UTF-16 unit limit.
- `ask MESSAGE [--yes]` shows the requested change and asks before sending it.
  The server can write on the first request and offers no preview-only mode.
  Review the returned stage and status. A proposal, clarification or running
  workflow does not mean the request completed. Scholar sends no follow-up
  confirmation automatically.
- `undo WORKFLOW_ID [--yes]` asks before canceling events created by a completed
  workflow. Use the workflow UUID printed by ask within seven days of creation.
  Direct event changes without a workflow ID cannot be undone this way.
  Partial undo exits 1 and lists canceled and failed event IDs.

For ask and undo, `--yes` authorizes the operation without a prompt. JSON and
noninteractive use require it (exit 2 if missing). Declining exits 7.
For scripted retries, append `--request-id UUID` to note or ask on the first
attempt and use the same UUID and text on retry. Otherwise each invocation
generates a fresh UUID. Notes use `client_mutation_id` and ask uses
`idempotency_key`. The scheduler can replay completed event commands, but
workflow replay is not guaranteed. Check the calendar before repeating an
uncertain request. The CLI never automatically retries these writes.

JSON successes include `demo` and the following fields.

| Command | Other success fields |
| --- | --- |
| free | `slots` array of objects with RFC 3339 `start` and `end`, plus `truncated` and `connected_partial` booleans |
| note | `note` object with string `id` and `title` |
| ask | `stage` string and nullable `status`, `assistant_message`, `workflow_id`, `event_id`, `steps` array and `intent` object |
| undo | `workflow_id` string and `canceled_event_ids` string array |

Errors use the existing stderr JSON shape. Allowance exhaustion exits 1 and
shows the local reset time with UTC offset when provided. Some credit errors
omit the reset. An ordinary rate limit reports throttling separately.

## Full-screen week and agenda

Run `scholar` with terminal input and output, or `scholar --demo` to practice with invented events. With either stream redirected, both commands print help. Use `--help` for help in a terminal. Set `NO_COLOR` to disable color. For screen readers, the one-line commands above provide plain text.

- Left and Right select a day in the seven days starting today. Up and Down select an event. Enter opens details and Esc returns.
- Press `a` to book on the selected day. Tab between title, local time, duration and location. Press Enter to review, then `y` to submit. A conflict requires a second `y` to allow overlap. Press Esc to cancel before submitting.
- Press `r` to refresh or retry a failed request. A booking retry uses the same request, even after approving an overlap. If you quit during booking, check the calendar before starting another booking.
- Viewing uses read access. Booking needs `agent:write`. If access is denied, quit and restart after updating permissions or logging in again.
- Press `q` outside text entry or Ctrl+C anywhere to quit.

## Workspace shortcuts

Press **F1** for help in the composer or **?** outside text entry. Esc closes help and returns focus. Navigation works from the center, sidebar and inspector. Close a search or confirmation prompt with Esc before switching views.

| Keys | Action |
| --- | --- |
| Ctrl+N / Ctrl+K | Start a chat / search chats, messages, commands and lanes |
| Ctrl+O / Ctrl+L / Ctrl+E | Open Calendar / Lanes / Jobs and Inbox |
| Ctrl+B / Ctrl+A | Open Machines / Contacts and A2A |
| Ctrl+G / Ctrl+T | Open Settings / switch theme |
| Ctrl+P, then 1–9 | Open the matching chat number. Release Ctrl before typing the digit. Use Ctrl+K to find higher numbers. |
| 1–9 outside text entry | Go straight to the matching chat |
| F2 / F3 / F6 | Toggle the menu / toggle Lanes and Today / cycle visible panes |
| F4 in chat | Copy a Coordinator suggestion to an empty draft for review |
| x in Steps | Select or remove a completed excerpt from the next handoff |
| F5 in chat | Review a retained retry |
| Tab / Shift+Tab | Move between controls or form fields. Tab completes a unique suggestion. |
| Enter / Shift+Enter | Send or review / insert a line break |
| Ctrl+J / Ctrl+U | Insert a line break where distinguishable / clear the draft |
| Page Up / Page Down / End | Scroll through a chat / resume following output with End |
| Arrows / Enter | Select a day or item / show details or actions |
| a in Calendar / e in Lanes | Start an event / address a draft to the selected lane |
| r in Calendar, Lanes, Machines or Contacts | Refresh |
| Enter in Machines | Start a chat with the selected runtime |
| Enter / m / t in Contacts | Message a paired agent / request a meeting / read a peer thread |
| c in Contacts | Read the selected contract. Use arrows to scroll and Esc to return. |
| Enter in Settings / t / o | Toggle writes / switch theme / toggle session overlap consent |
| y / n in a confirmation | Confirm / cancel |
| Esc | Close a drawer, go back or interrupt the current turn |
| q outside text entry / Ctrl+C anywhere | Quit |

If the terminal sends Enter for both line-break combinations, use Ctrl+K and choose **Insert newline**. While typing, question marks and digits are part of the draft. The chat shortcut uses two keystrokes so it also works in terminals that cannot distinguish Ctrl+digit.


## Live workspace

Run `scholar` in an interactive terminal for live data. `scholar --demo` runs locally with invented data, including a sample Coordinator, and never starts Hermes or the hub. Try `/today`, `/free 90m` or `/add today 16:30 330 Lab prep` in demo. Select **Settings** with Ctrl+G, press Enter to allow changes and Esc to return. Use `/ask propose lab` to review an assistant proposal.

### Coordinator

The default chat destination is your [Hermes agent](https://hermesagent.com/docs/developer-guide/programmatic-integration). Configure your model and subscription in Hermes. Scholar does not choose a provider. A live turn can use the agent's own tools and permissions, so enable writes before sending. The Coordinator instruction asks Hermes to plan and route work and leave code changes to workers. Your Hermes tool policy still governs what the agent can do.

Each tab uses its own ordinary Hermes session. On first send, Scholar runs `hermes gateway attach --json --start`. If unavailable, start Hermes and try `/recover` to request gateway recovery without resending a message. Each connection uses a fresh ticket. Only loopback WebSockets are accepted. Use **y** to approve a Hermes request once or **n** to deny it. Type a clarification and press Enter to reply. Esc stops local follow and requests an interrupt when connected. Check Hermes for any ongoing work.

When the attach command fails for a new chat, the optional [Hermes API server](https://hermesagent.com/docs/user-guide/features/api-server) fallback requires `API_SERVER_ENABLED=true` and `API_SERVER_KEY` in the environment. It streams from the local server on port 8642 and keeps the same session key within the tab. It uses default model settings and lacks interactive gateway approvals. Open a new chat to return to the gateway.

Tab to destination, model, effort, permissions or steps. Use arrows to change a selection, then Esc to resume editing. List supported Hermes model names in `SCHOLAR_HERMES_MODELS` separated by commas. The gateway receives a per-turn override when a model or reasoning level is selected. Other destinations use their own defaults.

A Coordinator action is a suggestion. **F4** places it in an empty draft. Inspect the text and press Enter to open the requested view, run a read or review a change. Results stay in the TUI unless you explicitly share them. Use **Ctrl+G** to restore read-only mode at any time.

### Schedule and hand off

- `/week` and `/today` include selected shared calendars. Watch for incomplete coverage. `/free 90m` shows available times.
- `/add today 14:00 60 Lab prep | Room 2` checks a personal event. Enter accepts one clash, Tab changes the selection and **r** returns a time draft with free alternatives. **y** confirms the booking after overlap review. A concurrent change may still overlap. Settings **o** preapproves overlaps for this session only.
- `/ask MESSAGE` or ordinary text with ScholarCal selected may schedule immediately on confirmation. A supported uncommitted proposal opens its own review. Check Calendar before using F5 to retry an uncertain request. `/undo` reviews the last completed workflow and `/note TEXT` reviews a note.
- Use `/lanes`, `/jobs`, `/enable NAME` and `/disable NAME` to inspect the hub or review a toggle. In Jobs, arrows select and Enter reopens an existing job without enqueueing. Use **r** to refresh.
- Address `@codex-1 owner/repo branch :: instruction` to an eligible lane or use `@auto` for the reviewed candidates. Shift+Tab from an empty draft selects Steps. Arrows select a message, **x** marks or removes its visible excerpt and Esc restores the draft. Review the exact brief and possible calendar logging before **y**. Esc keeps the draft. Dispatch requires an operator-managed runner loop.
- `SCHOLAR_CONTACTS` is an optional comma-separated list of display names. Type `@contact:Alex` and Enter to insert a name in a ScholarCal draft. Use `@lane:Alex` to distinguish a worker. Send actual invitations through ScholarCal.

### Hub configuration

Set `SCHOLAR_HUB_PATH` to an absolute hub checkout path. For a source checkout also set `SCHOLAR_RUNNER_DIR` to the absolute directory containing `runner.ts` and `state_dir.ts`. For example, in PowerShell:

```powershell
$env:SCHOLAR_HUB_PATH = "$HOME/HermesWork/ops/sc-hub-scholarcal"
$env:SCHOLAR_RUNNER_DIR = "$HOME/HermesWork/lane-coordinator/skills/scholar-coordination/scripts"
scholar
```

Scholar detects this layout when present. Otherwise it uses the current folder and the installed coordination CLI. Runner operations use the selected checkout and never start a dispatch loop. The inspector shows available usage windows and sample age. A device name is resolved once per session when available, otherwise a shortened identifier is shown.

### Machines and Contacts / A2A

**Ctrl+B** lists your computers, their online status and advertised runtimes. Select a runtime with the arrows and press Enter. The chat stays on that machine and runtime, even when another computer has the same name. The server requires a key from a verified computer to start a job. Choose **Connect this agent** in ScholarCal on the sending computer.

**Ctrl+A** opens Contacts. Press Enter to message a trusted contact's paired agent or **m** to request a meeting. Use a saved contact name or email. A peer message needs an active pairing and the recipient's messages grant. If ScholarCal asks for owner approval, review it in ScholarCal. The TUI can only wait for that decision.

You can also start from the Coordinator. **F4** copies its suggestion into a draft. These examples work as direct commands in a new chat.

- `/machine Laptop | codex | How is the build?` selects Codex. Use `claude-code` for Claude Code.
- `/peer Fran | Are you available next week?` addresses Fran's paired agent.
- `/meet Fran | 30 | 2027-01-15,2027-01-18 | morning | Check-in` requests a 30-minute meeting. Use 5–480 minutes and up to 14 comma-separated dates. Choose morning, afternoon, evening, night, any or an exact 24-hour time in your time zone. An exact time requires a date.
- `/thread THREAD_UUID` reads a peer thread, including replies. Press **t** in Contacts to start this command. Expand an answer in Steps to find the thread ID.

Press Enter to review the recipient and request. **y** sends when writes are enabled. **Esc** cancels the review. After submission Esc stops following the request, which may still run. **F5** reviews an interrupted or retryable request with its original ID. Check the status before starting a separate request.

Agent chats keep follow-up messages on the same thread. Slash commands and lane mentions in these chats are literal message text. Replies cannot trigger Coordinator actions or become lane excerpts. Use **Ctrl+N** to return to a new Coordinator chat.

The peer messaging commands require the server's public peer-messages routes. Incoming meeting actions are available only through ScholarCal until the public API exposes them.

#### Read task contracts

The Contacts view lists contracts, including drafts visible to you. Select one and press **c** for the terms and thread. Sending or claiming a contract is outside this view.

On servers requiring a device signature, connect the ScholarCal companion to the same account and set `SCHOLARCAL_MCP_PORT` to its active local bridge port (usually `47821`) before starting Scholar. The companion signs contract reads with its device-bound key. Scholar sends only the read request to the local bridge and keeps your configured API key on the ScholarCal origin. With no port configured, contract reads use the public API directly.
