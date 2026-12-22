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

## Full-screen week and agenda

Run `scholar` with terminal input and output, or `scholar --demo` to practice with invented events. With either stream redirected, both commands print help. Use `--help` for help in a terminal. Set `NO_COLOR` to disable color. For screen readers, the one-line commands above provide plain text.

- Left and Right select a day in the seven days starting today. Up and Down select an event. Enter opens details and Esc returns.
- Press `a` to book on the selected day. Tab between title, local time, duration and location. Press Enter to review, then `y` to submit. A conflict requires a second `y` to allow overlap. Press Esc to cancel before submitting.
- Press `r` to refresh or retry a failed request. A booking retry uses the same request, even after approving an overlap. If you quit during booking, check the calendar before starting another booking.
- Viewing uses read access. Booking needs `agent:write`. If access is denied, quit and restart after updating permissions or logging in again.
- Press `q` outside text entry or Ctrl+C anywhere to quit.
