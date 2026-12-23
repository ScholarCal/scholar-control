# Scholar workspace in the terminal

**Design for the private Rust client · phase 1.** Open `scholar` in a terminal to start a chat, check which worker can take a job, or book time without losing your draft. In this design Calendar houses the existing week, day details and booking form. Today the executable opens directly on that week. Keep the Python menu, redirected help, demo and [one-line commands](commands.md) intact.

The [Maxwell overview](https://github.com/Nyquest-ai/maxwell) and [guide](https://github.com/Nyquest-ai/maxwell/blob/main/docs/GUIDE.md) inform the pane layout and explicit handoff review. These sketches use invented data. The contracts are [TRM-001 through TRM-011](https://github.com/ethanrxla/smartcalendar/blob/main/docs/spec/terminal.md), the [public API](https://github.com/ethanrxla/smartcalendar/blob/main/docs/api/scholarcal-openapi.yaml) and the [coordination runner](https://github.com/ethanrxla/scholar-coordination/blob/main/skills/scholar-coordination/references/runner.md).

## Reading the screens

Each pair shows the same task at 80×24 and 160×45. `>` marks focus, `_` the caret, `[+]` a folded step and `[-]` an open one. Bars fill from the left with remaining capacity. F2 opens navigation and F3 opens lanes and agenda. At compact size each is a temporary drawer over the center. Esc restores the exact cursor, scroll position and selection.

### Home

**80×24**

```text
+------------------------------------------------------------------------------+
| F2 Menu    [ New chat ]    Ctrl+K Search             F3 Lanes / Today        |
|------------------------------------------------------------------------------|
|                                                                              |
|                                                                              |
|         What would you like to plan?                                         |
|                                                                              |
|         [ Find 90 minutes ]    [ Check lanes ]                               |
|         [ Open Calendar ]      [ Review Inbox ]                              |
|                                                                              |
|         Try /free 90m or address a worker with @.                            |
|                                                                              |
|                                                                              |
|                                                                              |
|                                                                              |
|                                                                              |
|  +------------------------------------------------------------------------+  |
|  | _                                                                      |  |
|  |                                                                        |  |
|  +------------------------------------------------------------------------+  |
|  [ScholarCal]  [Model: default]  [Effort: auto]  [Read only]                 |
|------------------------------------------------------------------------------|
| Enter review   Shift+Enter newline   Ctrl+K search                           |
+------------------------------------------------------------------------------+
```

**160×45**

```text
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
| SCHOLAR                  || [ New chat ]    Review sync     +                       Ctrl+K Search                  || LANES                       F3         |
|                          ||----------------------------------------------------------------------------------------|| Updated 10:10                          |
| + New chat       Ctrl+N  ||                                                                                        ||                                        |
|   Search         Ctrl+K  ||                                                                                        || codex-1   /   Codex   /   studio       |
|                          ||         What would you like to plan?                                                   || READY    1/2 in_flight   0 waiting     |
|   Calendar               ||                                                                                        || 5h       [#######...] 70% LEFT         |
|   Lanes                  ||         [ Find 90 minutes ]    [ Check lanes ]                                         || Weekly   [####......] 40% LEFT         |
|   Jobs / Inbox      (1)  ||         [ Open Calendar ]      [ Review Inbox ]                                        ||                                        |
|                          ||                                                                                        || ------------------------------------   |
| -----------------------  ||         Try /free 90m or address a worker with @.                                      ||                                        |
|                          ||                                                                                        || claude-2  /   Claude  /   desk         |
| CONVERSATIONS            ||                                                                                        || DISABLED 0/1 in_flight   1 waiting     |
|                          ||                                                                                        || Reason   Reserved for review           |
|   Review sync            ||                                                                                        || 5h --    Weekly --                     |
|   Lab prep               ||         Wed 23 Dec   /   10:10 local                                                   || Overall  [#####.....] 55% LEFT         |
|   Week plan              ||                                                                                        ||                                        |
|                          ||         Next up     11:00  Design review                                               || ------------------------------------   |
|                          ||         Available   12:00-14:00                                                        ||                                        |
|                          ||                                                                                        || gemini-a  /   Gemini  /   hub          |
|                          ||         Ctrl+K to find a chat, command or lane.                                        || CAPPED   0/1 in_flight   0 waiting     |
|                          ||                                                                                        || 5h       --                            |
|                          ||                                                                                        || Weekly   [#.........] 10% LEFT         |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || [ All lanes ]   [ Refresh ]            |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || ====================================   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || TODAY    Wed 23 Dec    UTC-05:00       |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || NEXT     11:00-12:00                   |
|                          ||                                                                                        ||          Design review                 |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:00-14:30                   |
|                          ||                                                                                        ||          Office hours                  |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:45-15:15                   |
|                          ||  +----------------------------------------------------------------------------------+  ||          Study group                   |
|                          ||  | _                                                                                |  ||                                        |
|                          ||  |                                                                                  |  || [ Open week ]                          |
| -----------------------  ||  +----------------------------------------------------------------------------------+  ||                                        |
| Theme    Midnight        ||  [ScholarCal]  [Model: default]  [Effort: auto]  [Read only]                           ||                                        |
| Settings                 ||----------------------------------------------------------------------------------------||                                        |
|                          || Enter review   Shift+Enter newline   Ctrl+K search                                     ||                                        |
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
```

### Chat in progress

**80×24**

```text
+------------------------------------------------------------------------------+
| F2 Menu    [ Review sync ]    Ctrl+K Search             F3 Lanes / Today     |
|------------------------------------------------------------------------------|
|  YOU   10:05   /free 90m                                                     |
|  [+] ScholarCal   Checked working hours and busy times                       |
|      Today 12:00-14:00 is open.                                              |
|                                                                              |
|  YOU   10:09   @codex-1 Review the sync tests.                               |
|  [+] Handoff approved   1 excerpt   No calendar data                         |
|  [-] Job R17   running   codex-1   attempt 1                                 |
|      Read 3 test files. Checking the offline case...                         |
|                                                                              |
|  CODEX   partial                                                             |
|      The reconnect test covers a timeout, but the next                       |
|                                                                              |
|                                                                              |
|  +------------------------------------------------------------------------+  |
|  | Check duplicate rows too._                                             |  |
|  |                                                                        |  |
|  +------------------------------------------------------------------------+  |
|  [codex-1]  [Model: default]  [Effort: auto]  [Writes on]                    |
|------------------------------------------------------------------------------|
| Esc interrupt   Shift+Enter newline   Tab controls                           |
+------------------------------------------------------------------------------+
```

**160×45**

```text
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
| SCHOLAR                  || [ Review sync ]    Week plan     +                       Ctrl+K Search                 || LANES                       F3         |
|                          ||----------------------------------------------------------------------------------------|| Updated 10:10                          |
| + New chat       Ctrl+N  ||  YOU   10:05   /free 90m                                                               ||                                        |
|   Search         Ctrl+K  ||  [+] ScholarCal   Checked working hours and busy times                                 || codex-1   /   Codex   /   studio       |
|                          ||      Today 12:00-14:00 is open.                                                        || READY    1/2 in_flight   0 waiting     |
|   Calendar               ||                                                                                        || 5h       [#######...] 70% LEFT         |
|   Lanes                  ||  YOU   10:09   @codex-1 Review the sync tests.                                         || Weekly   [####......] 40% LEFT         |
|   Jobs / Inbox      (1)  ||  [+] Handoff approved   1 excerpt   No calendar data                                   ||                                        |
|                          ||  [-] Job R17   running   codex-1   attempt 1                                           || ------------------------------------   |
| -----------------------  ||      Read 3 test files. Checking the offline case...                                   ||                                        |
|                          ||                                                                                        || claude-2  /   Claude  /   desk         |
| CONVERSATIONS            ||  CODEX   partial                                                                       || DISABLED 0/1 in_flight   1 waiting     |
|                          ||      The reconnect test covers a timeout, but the next                                 || Reason   Reserved for review           |
| > Review sync            ||                                                                                        || 5h --    Weekly --                     |
|   Lab prep               ||      assertion only checks the cached title. I am checking whether                     || Overall  [#####.....] 55% LEFT         |
|   Week plan              ||      the calendar actually refreshes after the retry.                                  ||                                        |
|                          ||                                                                                        || ------------------------------------   |
|                          ||      [ Follow output ]   [ Open job ]                                                  ||                                        |
|                          ||                                                                                        || gemini-a  /   Gemini  /   hub          |
|                          ||      Last update 10:10:04    Esc interrupts local follow.                              || CAPPED   0/1 in_flight   0 waiting     |
|                          ||                                                                                        || 5h       --                            |
|                          ||                                                                                        || Weekly   [#.........] 10% LEFT         |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || [ All lanes ]   [ Refresh ]            |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || ====================================   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || TODAY    Wed 23 Dec    UTC-05:00       |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || NEXT     11:00-12:00                   |
|                          ||                                                                                        ||          Design review                 |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:00-14:30                   |
|                          ||                                                                                        ||          Office hours                  |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:45-15:15                   |
|                          ||  +----------------------------------------------------------------------------------+  ||          Study group                   |
|                          ||  | Check duplicate rows too._                                                       |  ||                                        |
|                          ||  |                                                                                  |  || [ Open week ]                          |
| -----------------------  ||  +----------------------------------------------------------------------------------+  ||                                        |
| Theme    Midnight        ||  [codex-1]  [Model: default]  [Effort: auto]  [Writes on]                              ||                                        |
| Settings                 ||----------------------------------------------------------------------------------------||                                        |
|                          || Esc interrupt   Shift+Enter newline   Tab controls                                     ||                                        |
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
```

### Lanes

**80×24**

```text
+------------------------------------------------------------------------------+
| F2 Menu    [ Lanes ]    Ctrl+K Search             F3 Lanes / Today           |
|------------------------------------------------------------------------------|
|  WORKERS    1 ready    1 disabled    1 capped                                |
|                                                                              |
|  > codex-1    Codex    studio    READY       1/2 running   0 waiting         |
|    5h [#######...] 70% LEFT     Weekly [####......] 40% LEFT                 |
|                                                                              |
|    claude-2   Claude   desk      DISABLED    0/1 running   1 waiting         |
|    Reserved for review     5h --    Weekly --    Overall 55% LEFT            |
|                                                                              |
|    gemini-a   Gemini   hub       CAPPED      0/1 running   0 waiting         |
|    5h --   Weekly [#.........] 10% LEFT   Start requires >10% LEFT           |
|                                                                              |
|    [ Disable... ]   [ Enqueue... ]   [ View jobs ]                           |
|                                                                              |
|                                                                              |
|                                                                              |
|                                                                              |
|  Auto queue   1 unassigned    A09 waits for A08                              |
|  Disabled workers finish active jobs.                                        |
|------------------------------------------------------------------------------|
| Up/Down select   Enter actions   r refresh   Esc back                        |
+------------------------------------------------------------------------------+
```

**160×45**

```text
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
| SCHOLAR                  || [ Lanes ]    Review sync     +                       Ctrl+K Search                     || LANES                       F3         |
|                          ||----------------------------------------------------------------------------------------|| Updated 10:10                          |
| + New chat       Ctrl+N  ||  WORKERS    1 ready    1 disabled    1 capped                                          ||                                        |
|   Search         Ctrl+K  ||                                                                                        || codex-1   /   Codex   /   studio       |
|                          ||  > codex-1    Codex    studio    READY       1/2 running   0 waiting                   || READY    1/2 in_flight   0 waiting     |
|   Calendar               ||    5h [#######...] 70% LEFT     Weekly [####......] 40% LEFT                           || 5h       [#######...] 70% LEFT         |
| > Lanes                  ||                                                                                        || Weekly   [####......] 40% LEFT         |
|   Jobs / Inbox      (1)  ||    claude-2   Claude   desk      DISABLED    0/1 running   1 waiting                   ||                                        |
|                          ||    Reserved for review     5h --    Weekly --    Overall 55% LEFT                      || ------------------------------------   |
| -----------------------  ||                                                                                        ||                                        |
|                          ||    gemini-a   Gemini   hub       CAPPED      0/1 running   0 waiting                   || claude-2  /   Claude  /   desk         |
| CONVERSATIONS            ||    5h --   Weekly [#.........] 10% LEFT   Start requires >10% LEFT                     || DISABLED 0/1 in_flight   1 waiting     |
|                          ||                                                                                        || Reason   Reserved for review           |
|   Review sync            ||    [ Disable... ]   [ Enqueue... ]   [ View jobs ]                                     || 5h --    Weekly --                     |
|   Lab prep               ||                                                                                        || Overall  [#####.....] 55% LEFT         |
|   Week plan              ||                                                                                        ||                                        |
|                          ||  SELECTED   codex-1 / studio                                                           || ------------------------------------   |
|                          ||    Start requires >10% LEFT in every applicable window.                                ||                                        |
|                          ||    Sampled 10:10:00     SSH     1 open slot                                            || gemini-a  /   Gemini  /   hub          |
|                          ||                                                                                        || CAPPED   0/1 in_flight   0 waiting     |
|                          ||    R17    running       Review sync tests                                              || 5h       --                            |
|                          ||    R12    done          Check fixtures          [ Read reply ]                         || Weekly   [#.........] 10% LEFT         |
|                          ||                                                                                        ||                                        |
|                          ||  UNASSIGNED                                                                            || [ All lanes ]   [ Refresh ]            |
|                          ||    A09    auto          Waiting for prerequisite A08                                   ||                                        |
|                          ||                                                                                        || ====================================   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || TODAY    Wed 23 Dec    UTC-05:00       |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || NEXT     11:00-12:00                   |
|                          ||                                                                                        ||          Design review                 |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:00-14:30                   |
|                          ||                                                                                        ||          Office hours                  |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:45-15:15                   |
|                          ||                                                                                        ||          Study group                   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || [ Open week ]                          |
| -----------------------  ||  Auto queue   1 unassigned    A09 waits for A08                                        ||                                        |
| Theme    Midnight        ||  Disabled workers finish active jobs.                                                  ||                                        |
| Settings                 ||----------------------------------------------------------------------------------------||                                        |
|                          || Up/Down select   Enter actions   r refresh   Esc back                                  ||                                        |
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
```

### Schedule proposal

**80×24**

```text
+------------------------------------------------------------------------------+
| F2 Menu    [ Lab prep ]    Ctrl+K Search             F3 Lanes / Today        |
|------------------------------------------------------------------------------|
|  YOU   Add Lab prep today at 14:00 for an hour.                              |
|                                                                              |
|  PROPOSAL   Personal   Wed 23 Dec 2026   UTC-05:00                           |
|  Lab prep   14:00-15:00   60 min   Not booked                                |
|                                                                              |
|  + Clash 1 of 2 ---------------------------------------------+               |
|  | 14:00-14:30   Office hours    [ Confirm ]  [ Reschedule ] |               |
|  +-----------------------------------------------------------+               |
|                                                                              |
|  + Clash 2 of 2 ---------------------------------------------+               |
|  | 14:45-15:15   Study group   > [ Confirm ]  [ Reschedule ] |               |
|  +-----------------------------------------------------------+               |
|                                                                              |
|                                                                              |
|                                                                              |
|                                                                              |
|  Schedule over clashes [off]    0 of 2 confirmed                             |
|  [ Review booking ]   [ Edit ]   [ Cancel ]                                  |
|------------------------------------------------------------------------------|
| Tab action   Enter choose   Esc back to draft                                |
+------------------------------------------------------------------------------+
```

**160×45**

```text
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
| SCHOLAR                  || [ Lab prep ]    Review sync     +                       Ctrl+K Search                  || LANES                       F3         |
|                          ||----------------------------------------------------------------------------------------|| Updated 10:10                          |
| + New chat       Ctrl+N  ||  YOU   Add Lab prep today at 14:00 for an hour.                                        ||                                        |
|   Search         Ctrl+K  ||                                                                                        || codex-1   /   Codex   /   studio       |
|                          ||  PROPOSAL   Personal   Wed 23 Dec 2026   UTC-05:00                                     || READY    1/2 in_flight   0 waiting     |
|   Calendar               ||  Lab prep   14:00-15:00   60 min   Not booked                                          || 5h       [#######...] 70% LEFT         |
|   Lanes                  ||                                                                                        || Weekly   [####......] 40% LEFT         |
|   Jobs / Inbox      (1)  ||  + Clash 1 of 2 ---------------------------------------------+                         ||                                        |
|                          ||  | 14:00-14:30   Office hours    [ Confirm ]  [ Reschedule ] |                         || ------------------------------------   |
| -----------------------  ||  +-----------------------------------------------------------+                         ||                                        |
|                          ||                                                                                        || claude-2  /   Claude  /   desk         |
| CONVERSATIONS            ||  + Clash 2 of 2 ---------------------------------------------+                         || DISABLED 0/1 in_flight   1 waiting     |
|                          ||  | 14:45-15:15   Study group   > [ Confirm ]  [ Reschedule ] |                         || Reason   Reserved for review           |
|   Review sync            ||  +-----------------------------------------------------------+                         || 5h --    Weekly --                     |
| > Lab prep               ||                                                                                        || Overall  [#####.....] 55% LEFT         |
|   Week plan              ||                                                                                        ||                                        |
|                          ||    Confirm keeps the proposed time alongside this event.                               || ------------------------------------   |
|                          ||    Reschedule moves the draft. Existing events stay put.                               ||                                        |
|                          ||                                                                                        || gemini-a  /   Gemini  /   hub          |
|                          ||    Next open hour    15:15-16:15    [ Use this time ]                                  || CAPPED   0/1 in_flight   0 waiting     |
|                          ||                                                                                        || 5h       --                            |
|                          ||                                                                                        || Weekly   [#.........] 10% LEFT         |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || [ All lanes ]   [ Refresh ]            |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || ====================================   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || TODAY    Wed 23 Dec    UTC-05:00       |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || NEXT     11:00-12:00                   |
|                          ||                                                                                        ||          Design review                 |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:00-14:30                   |
|                          ||                                                                                        ||          Office hours                  |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        ||          14:45-15:15                   |
|                          ||                                                                                        ||          Study group                   |
|                          ||                                                                                        ||                                        |
|                          ||                                                                                        || [ Open week ]                          |
| -----------------------  ||  Schedule over clashes [off]    0 of 2 confirmed                                       ||                                        |
| Theme    Midnight        ||  [ Review booking ]   [ Edit ]   [ Cancel ]                                            ||                                        |
| Settings                 ||----------------------------------------------------------------------------------------||                                        |
|                          || Tab action   Enter choose   Esc back to draft                                          ||                                        |
+--------------------------++----------------------------------------------------------------------------------------++----------------------------------------+
```
