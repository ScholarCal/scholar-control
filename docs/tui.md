# Scholar workspace in the terminal

## Why

> the tui looks pretty sweet btw. my vision for it is like it is kind of cleaner to route jobs than using discord. discord is also good, but this TUI bakes in the lane coordinator and scholarcal A2A as well. which kills 3 birds with 1 stone

— Ethan

## Overview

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

## ScholarCal branding

The splash is the first interactive Home paint. Put the same mascot beside the empty chat suggestions and a static mark beside ScholarCal in the navigation header. Keep the composer focused from launch. The first message replaces the large art. These are placement sketches of the settled state, with color flattened for Markdown.

```text
Home / splash / empty chat                  Sidebar
      ▄▄████▄▄
    ▄█▀      ▀█▄    ScholarCal               ▄███▄  ScholarCal
   █  ▄██████▄  █   What would you like      █ ▪▪█  [ New chat ]
  █  █▀      ▀█  █  to plan?                 ▀██▀⠁  Search
  █  █ ▄▄  ▄▄ █ ▄█▀
  █  ▀█▄▄▄▄▄▄█▄█▀   [ Find 90 minutes ]
   █▄   ▄▄██▀▀ █    [ Check lanes ]
  ▄▄████▀▀▄▄▄█▀
      ▀▀▀▀▀         > _
```

```text
NO_COLOR                         Sidebar
    .------.
   / .----. \    ScholarCal        .---.  ScholarCal
  | ( o  o ) | /  [ Check lanes ]  (o o)  [ New chat ]
   \ '----' _/                     '--/   Search
  --'------'     > _
```

| Terminal | Large mark limit (cells) | Source samples per half-block frame | Sidebar limit |
| --- | --- | --- | --- |
| 80×24 | 20×10 beside actions | 20×20 | 6×3 in F2 drawer |
| 160×45 | 36×18 above actions | 36×36 | 6×3 in left pane |

Fit within the available space. Shrink or hide decorative art before displacing a control, draft or footer. In truecolor, pair upper and lower RGB samples as foreground and background on `▀`, using `▄` or `█` for lower-only or solid fills. Composite transparency against the current surface. Without truecolor use Braille dots (2×4 samples per cell) for the silhouette and visor highlights. With unsupported glyphs or `NO_COLOR` use plain ASCII. Under `NO_COLOR` reset both colors and disable motion.

### Icon colors and motion

Sampled from [AppIcon-1024-dark.png](https://github.com/ethanrxla/smartcalendar/blob/5b61f37ac8302e637ffdc48f8b9ac1da9f64f117/ios/App/App/Assets.xcassets/AppIcon.appiconset/AppIcon-1024-dark.png) at zero-based (x, y) from the top left. In Midnight keep the existing shell colors below and use this palette in the artwork.

| Icon sample | Pixel | Midnight use |
| --- | --- | --- |
| Deep navy `#0C1220` | (698, 276) | Mark background and visor shadows |
| ScholarCal blue `#3C80DA` | (566, 554) | Head and ring |
| Light-blue glow `#7CD9FB` | (168, 458) | Eyes and rim highlights |
| Violet `#7A60FC` | (650, 674) | Orbit trail |

Daylight keeps its dark text and focus colors. Retain dark edges around pale highlights on the light surface. Keep the wordmark and action labels in theme text colors throughout the animation.

**Phase 2 generation contract.** Commit `scripts/brand/gif_to_frames.py` and its generated `crates/scholar/src/screen/brand_frames.rs` together. Use the [real logo GIF](https://github.com/ethanrxla/smartcalendar/blob/5b61f37ac8302e637ffdc48f8b9ac1da9f64f117/public/images/brand/scholarcal_logo.gif) for motion and the dark icon for the static mark. The human-orbit GIFs under `docs/brand/sources/` and `companion/robot.html` are visual references. No hand-authored animation frames.

1. Accept local GIF and PNG paths. Pin the decoder and resampler versions. Record source revision, SHA-256 digests, dimensions and delays in generated comments. Omit paths and timestamps.
2. Honor GIF disposal, offsets and transparency on the full 384×384 canvas before sampling each frame. Keep one fixed transform across the sequence so the entrance, orbit and scale changes survive. Downsample premultiplied RGBA with a fixed box filter and rounding rule. Emit both sizes, delays and static variants in stable row order. Regenerate and review the diff on logo changes. Normal Rust builds need no Python, network or image files.
3. Paint embedded frame 0 immediately with the wordmark and live controls. The opening is faint. Use the icon for static views. A worker schedules the 44 frames at source timing (50 ms each, 20 fps, 2.2 s total). Use elapsed time, skip late frames and invalidate only the art region. Input always wins. Play once on entry, settle on the icon and stop ticks at idle or when hidden. Cancel on typing. With `--no-anim`, reduced motion or `NO_COLOR`, start static and never schedule ticks.


## Moving around

At 132 columns and above, reserve 28 cells for navigation and 42 for the inspector, including borders. Give the center the rest. Below 132 use drawers, one at a time. At less than 80×24 offer a resize hint and quit. Preserve state on every resize. Wrap by display cells, scroll long cards vertically, and keep the focused action and footer visible. The right pane scrolls independently, with the next event pinned above the remaining agenda on short screens.

| Where | Interaction |
| --- | --- |
| Anywhere | Ctrl+N starts an empty tab. Ctrl+K searches local messages, conversations, commands, lanes and settings. Arrows select, Enter opens, Esc dismisses. Every shortcut has a palette action. |
| Navigation | New chat, Search, Calendar, Lanes, Jobs / Inbox, then recent conversations with unread counts. Theme and Settings stay at the bottom. Opening an unread item jumps to its turn. Pending reviews stay until answered or dismissed. |
| Focus | F2/F3 focus or toggle the corresponding side. F6 cycles visible panes. Tab and Shift+Tab traverse controls within a pane, arrows move through lists or tabs. Enter expands a step or activates the selected control. Esc closes the topmost overlay first. |
| Calendar | Keep Left/Right day, Up/Down event, Enter details, `a` add, Tab fields, Enter review, `y` confirm focused choice, `n`/Esc cancel, `r` refresh. Use the same clash cards as chat. |
| Composer | Enter submits reads or opens review for actions. Shift+Enter inserts a newline. Offer Ctrl+J where distinguishable and a palette command for terminals that merge key codes. Paste always inserts text. Grow to six rows, then scroll. |
| Transcript | Page Up pauses following, End resumes. Show speaker, time and status. Enter on a collapsed tool or step reveals sanitized arguments, result and elapsed time. Stream available text in place. Never animate a completed response to simulate streaming. |
| Interrupt | Esc interrupts the focused turn when no overlay is open. Cancel unsent work, stop local follow for sent work and label it “May still be running”. Keep the draft and link to Jobs or Calendar for reconciliation. Never infer remote cancellation. |
| Exit | `q` outside text entry or Ctrl+C anywhere restores cursor, alternate screen and raw mode, including on errors or panic. Quitting cannot recall a submitted write. |

### Chat and handoff

Start with ScholarCal selected. Keep each tab's draft, transcript, scroll, destination and controls separate in memory. Allow one outstanding send per chat. A new reply elsewhere increments Inbox without stealing focus. Hold a second draft until the first completes. Switching tabs never sends it.

- Offer `/today`, `/week`, `/free 90m`, `/add`, `/ask`, `/note`, `/undo`, `/lanes`, `/jobs` and `/handoff` with inline completions. Unknown commands stay editable. Ordinary ScholarCal text uses the same reviewed scheduling flow as `/ask`. The separate public `/ask` endpoint answers meeting questions only.
- The assistant picker selects ScholarCal, auto or a configured lane. A leading `@codex-1` selects that destination visibly. Disambiguate lane and contact matches by kind. A contact inserts a reviewed name from user-provided contacts, never a silent send or invitation. Keep contact data out of worker context by default. For actual invitations direct users to ScholarCal's meeting-request flow.
- Model and Effort pickers show only supported combinations for the destination. Show fixed defaults and why controls are locked when the API or routing offers no override. Never append invented fields or command flags.
- Read only starts on. It permits browsing and local drafting, blocks all mutations including lane toggles, job enqueue and potentially writing assistant calls. Turning it off grants no extra server scope. Show destination and permission state on every review.
- Switching workers opens **Preview handoff**. Start with the new instruction and user-selected completed excerpts. Show destination, repo, branch, title, exact outgoing brief, omitted turns, length and any configured runner side effects such as calendar logging. Separate runner-added identifiers and continuation context from the user brief. Exclude hidden tool data, credentials, raw logs and unrelated calendar details. Allow removing excerpts or editing before **Confirm enqueue**. Changing destination or content invalidates approval. Cancel keeps the original draft. Never silently fail over or truncate.

## How it's built and installed

Today `scholar` is one Rust binary. It does not install coordination. The proposed TUI stays in that binary. Calendar and ScholarCal chat need no runner. Live Lanes needs Node.js 22.18 or newer, the `scholar-coordination` npm CLI and project-specific runner state on the hub. The operator configures SSH access from the hub to SSH lane hosts and signs in to each provider CLI on its lane. Installing the hub tools alone leaves worker access and the dispatch loop to the operator.

### Proposed setup flow

Never install silently. On first opening live Lanes, offer the same guided check as `scholar setup coordination`. Keep the rest of the workspace usable on decline or failure.

```text
Lanes · Not set up
Coordination is missing on this hub.
[ Set up coordination ]                         Esc Back
```

1. From the selected hub checkout detect Node and its version, npm if installation is needed, and `scholar-coordination --version`. If available, resolve `scholar-coordination state-dir` and check for initialized project state. Explain missing prerequisites or unreadable state. Never install Node, elevate privileges or overwrite damaged configuration.
2. Preview the checkout, global install scope and exact pending commands in order. The proposed install step is `npm i -g scholar-coordination`, subject to package availability verification before release. For missing project state the step is `scholar-coordination init` in that checkout. Skip completed steps. After installation probe state again before offering init. Require explicit approval for each change. Cancel, read-only mode or absent interactive consent permits checks only. Demo never probes the machine.
3. Stop on failure, show a sanitized reason and let the same action recheck before retry. Verify with `scholar-coordination runner status`. Distinguish an initialized hub with no configured lanes or a stopped loop from missing setup. Verification never starts a job.

### Runner boundary

For npm installs invoke `scholar-coordination runner …` and `scholar-coordination state-dir` as subprocesses. The script forms below describe the equivalent source checkout. Prefer the proposed versioned `runner status --json` contract under **Capacity is a hard gate** so the runner owns state interpretation. Until supported, use the read-only file join below for legacy versions. Reject malformed or unknown schemas as stale and block dispatch. Keep all mutations behind CLI commands.

A later Rust port could remove Node and npm from hub setup and avoid subprocess startup latency. Until the npm runner retires, two implementations would need matching locks, queue formats, quota checks and continuation behavior. Keep one runner implementation for v1.


## Lanes and Jobs

Run from the configured hub checkout. Below, `runner` means `node "$S/runner.ts"` with the installed skill's scripts directory S. Resolve the private state directory using `node "$S/state_dir.ts"` there. Pass separate arguments to a trusted executable without a shell. Do not inherit the TUI's API credential. Read only the fields needed from project state. Never edit runner files directly.

| Action | Runner boundary and result |
| --- | --- |
| Open or refresh | `runner status` gives a human summary. For structured fallback join `routing.json` lanes with `queue_state.json` jobs, limits and broken flags by label. Refresh on entry, every five seconds while visible, after commands and on `r`. Keep last good data marked stale on failure. |
| Disable | Show selected name and running count, collect a nonempty reason, confirm, then `runner lane disable NAME "reason"`. Running jobs continue. Pinned work waits. Show disabled_reason even when folded. |
| Enable | Review the prior reason, collect a local reason for the session activity list and confirm. Invoke `runner lane enable NAME` with no reason argument. The runner clears disabled_reason and rejects an enable reason. Re-read status. Enabling cannot repair a broken lane. |
| Enqueue | Write a one-element JSON array to a private, owner-only temporary FILE outside the checkout. Run `runner enqueue --from-jobs FILE`, then remove FILE even on failure. Verify the job in queue state. An operator-managed `runner run` loop performs dispatch. If stopped, show queued and explain how to start it. Never launch workers from chat. |
| Inbox and reply | Watch `queue_state.json` → `jobs[]` by repo and unique key. Display lane, status, wait_reason, error and each `replies[].{at,status,reply}`. Keep blocked, failed and continuation attempts distinct. Reopening a job never enqueues it. |
| Follow | For SSH, tail the active attempt's `<mid>.log` by byte offset, resolving only a validated dispatch UUID under the state directory. `<mid>.json` is its receipt. Replace provisional text with the corresponding queue reply once. Reset offsets on a new attempt. For device jobs stream state transitions and append each available reply. Show “Waiting for reply” when only final text is available. |

A lane-addressed chat and the Enqueue form produce the same record. For example:

```json
[{"repo":"demo/calendar","key":"R17","branch":"review/sync","title":"Review sync tests","prompt":"Review the sync tests.","lane":"codex-1"}]
```

Generate a unique key per turn. For automatic routing set `lane` to `auto` and restrict `lanes` to the reviewed candidates. Optional `provider` further narrows the set. Reject an empty set. Respect the device brief limit of 8,000 characters including runner framing. On lock contention retain the draft. Before retrying an uncertain enqueue check the original repo/key including terminal jobs, since only active duplicates are suppressed.

### Capacity is a hard gate

Show provider, host alias or device label, state, reason, in_flight/max_in_flight, assigned waiting and sample age. Count dispatching and running as in flight, queued and queued_cont as waiting. Count unassigned auto work separately. Each supported window shows a bar and numeric **% LEFT**. Use `100 - usedPercent` once, retaining precision for decisions. Never relabel an aggregate as a window. Show unavailable windows as `--` and an aggregate as Overall.

The runner's usage_cap is a ceiling on consumption. Each applicable window must have **strictly more** than `100 - usage_cap` left. With a cap of 90, 10% left waits and 11% left passes. The smallest remaining window governs. Block disabled, broken, coordinator, unconfigured, unreachable, full and ineligible workers. Failed, invalid, unknown or stale required readings never count as available.

Recheck at approval. Keep an ineligible pinned request as a draft. For auto, require at least one eligible reviewed candidate. Only the runner may pick and dispatch, rechecking flags, capacity and fresh usage at dispatch including continuations. If capacity changes, wait. Never bypass the gate, move a pin or switch a continuation. A cached display cannot authorize a start.

**Change needed in scholar-coordination:** add `runner status --json`. Current [runner.ts](https://github.com/ethanrxla/scholar-coordination/blob/main/skills/scholar-coordination/scripts/runner.ts) prints text and caches only an aggregate. Request versioned lane and job records, provider, safe host label, counts, flags, reasons, usage_cap, timestamp, applicable windows, separate 5h and weekly remaining values where supported, aggregate remaining and sample errors. Include an explicit fresh sampling option for first use and stale readings (older than 60 seconds). Until then use the file fallback for display, allow a fresh authoritative aggregate for gating, and keep enqueue unavailable without a valid sample. No scraping console prose or changes to the runner in this phase.

## Scheduling without surprises

All ScholarCal requests use the documented public API on the configured HTTPS origin. Paths below are relative to `/api/public/v1`. No database access, private routes or delegated calendar writes through a lane. The runner controls jobs separately. Disclose any runner calendar logging before enqueue and require explicit approval for that effect.

1. **Read.** Use `GET /events?start=…&end=…` for the week, today's agenda and next start. Use `GET /context` for owner time zone and working hours, then `GET /calendar/availability` with start, end and `include_connected=true` for gaps. Reuse the padded search in scholar-core. Check overlapping events too, since availability can miss long events. Keep both truncated and connected_partial warnings visible even for empty results. Display the local date and UTC offset, reject skipped or repeated wall times and compare elapsed duration.
2. **Review locally.** Enter on a scheduling draft builds a card showing destination calendar, title, start, end, zone, duration, location and coverage, with Confirm, Edit and Cancel. For unstructured text show the exact message and “ScholarCal may apply this request immediately”. There is no preview-only scheduler call. Editing invalidates approval. Esc before Confirm sends no mutation.
3. **Send once.** After Confirm, natural language uses `POST /assistant/schedule` with only `message` (1–8,000 characters) and a UUID `idempotency_key`. Keep one Action per request. For a concrete new personal event use `POST /events` with title, start_time, end_time, optional location, UUID and `force=false`. Keep one EventRequest through retries and overlap approval. Never submit both paths for the same booking.
4. **Interpret the receipt.** Render stage, status, assistant_message, steps and any workflow or event ID. A proposal is a review card, a clarification returns to the draft, and running stays pending. Refresh events after a confirmed change. Never treat HTTP 200 alone as booked. There is no documented generic proposal-confirm token. For a clearly uncommitted personal event, offer a new explicit event draft after checking the calendar. For unsupported changes show the proposal and direct the user to ScholarCal. Never synthesize a “yes” message.
5. **Recover.** Distinguish 409 conflict from COMMAND_IN_PROGRESS, deleted replay, invalid input, throttling, plan allowance and missing scope. Show a supplied reset in local time. On timeout keep the original request, check the calendar first and require deliberate retry with the same UUID and text. Workflow replay is not guaranteed. Never automatically repeat a write. A changed time or message starts a new request with a new UUID.
6. **Undo.** On a completed workflow show its ID, affected events and seven-day window from creation. Confirm before `POST /assistant/workflows/{workflow_id}/undo` with no body. Refresh on 200 or 207, listing canceled and failed event IDs separately for partial undo. Explain expiry on 410. Direct event bookings lack workflow undo. A note uses its own reviewed `POST /notes` with a stable client_mutation_id.

### Each clash has a choice

A clash is advisory. Keep the proposed time selectable and other proposals usable. For every distinct overlapping event, including new conflicts returned by the service, show title, interval, source and its own **Confirm / Reschedule** card. Confirm accepts that overlap only. Reschedule edits the proposed time, opens free alternatives and repeats the checks without moving existing events. Keep a visible count of choices. In the sketch, confirming Office hours leaves Study group undecided.

Default **Schedule over clashes** to off. After the user accepts each clash, show a final Confirm with the full list. For a direct event conflict retry `POST /events` with the original UUID and `force=true` only after approval. Recheck the list before forcing and reopen changed cards. The server flag applies to the entire booking, so explain that a concurrent change can still overlap. For an assistant conflict retain the request and surface available details, retrieving overlapping events for a known interval. If missing, ask for the time. Offer a reviewed direct booking only once non-commit is established. Never send force to the assistant.

Enabling **Schedule over clashes** explicitly preauthorizes overlap for this session's submitted personal bookings. Keep the setting visible and show each clash as preapproved with Reschedule available during review. It can skip repeat overlap confirmations. Keep initial request confirmation, read-only checks, handoffs, notes and undo independent. No background write on toggle.

### Trust and accessibility

Use the system keychain or SCHOLARCAL_API_KEY only. Never expose credentials in arguments, transcripts, logs, errors, fixtures or child environments. Reject redirects. Strip control sequences and redact echoed credentials from all API and runner text before rendering, indexing or forwarding, including split stream chunks. Treat output as text, never commands. Use agent:read for views and agent:write for mutations. Block known missing scopes locally, invalidate on 401 and remember scope denial on 403. The API lacks scope discovery for newly loaded keys. Full TRM-003 preflight needs upstream scope reporting. Never probe with a write.

Use rounded borders with ASCII fallback. Midnight uses navy canvas `#0B1220`, panels `#121E32`, text `#E6EDF7`, secondary `#A4B5CF`, focus `#78D9FF` and warning `#FFD088`. Daylight uses `#F7F9FC`, `#FFFFFF`, `#182338`, `#485A73`, `#005B91` and `#854300` respectively. Fall back to terminal colors where needed. With NO_COLOR set leave foreground and background reset. Always retain focus markers, text states, numeric percentages, reasons and labeled actions. Mouse clicks and wheel scrolling are optional equivalents. Preserve plain one-line output for screen readers.

## Responsiveness and measurement

Draw the interactive shell before loading credentials, spawning a runner or fetching the calendar. A single UI owner handles input, state transitions and dirty-region rendering. Construct Session and Agenda on their worker because they contain Rc. Keep network, keychain, filesystem, parsing and subprocess work off the UI thread. Use bounded channels, nonblocking submission, input priority and wakeups on worker results. Coalesce progress by turn, preserve final receipts and render only visible wrapped lines. Avoid a fixed 50 ms wait for results.

Show loading immediately in the affected pane. Keep navigation, typing and quit live. Time out requests and child processes, retain drafts and mark stale data. Offer `r` to retry reads or reopen write recovery. Tag replies by chat, turn, attempt and generation so late data cannot replace a newer view. Keep uncertain writes visible in Inbox.

These are proposed release budgets. Measure on a named Mac, Windows PC and Linux host, recording hardware, OS, build revision, dimensions, p50, p95 and worst case. Use a local PTY or ConPTY harness with deterministic fake services at both sizes. Exclude terminal emulator painting.

| Budget | Procedure per platform and size |
| --- | --- |
| First frame p95 < 50 ms | Time 100 fresh release process launches from spawn to receipt of the complete interactive shell including footer. Stall fake services for 10 seconds. Report first cold launch separately. |
| Key-to-frame p95 < 16 ms | Inject 1,000 individually timed edits, navigation and palette keys. Measure from PTY input write to receipt of the matching changed cell. Repeat during streamed output and stalled I/O. Each run must pass independently. |
| No frozen screen | Hold HTTP, child output and keychain separately for 30 seconds. Verify input and resize during each stall, no interaction gap over 100 ms under continuous input, timeout, retry and immediate local exit. |
| Release binary ≤ 15 MiB | Compare the stripped, uncompressed release executable for each target against 15,728,640 bytes in CI. Report deltas against main. Exclude debug symbols and archives. |

## Requirements and acceptance

Use ratatui TestBackend snapshots with a fixed clock, invented records and deterministic widths. Drive state tests without a terminal. Use a fake HTTP server and temporary runner fixtures only. The PTY benchmarks above supplement functional tests.

| ID | Requirement | Verification |
| --- | --- | --- |
| TUI-001 | MUST support all four screens at both sizes and collapse side panes at 80×24. | Eight snapshots plus 131/132-column resize and drawer focus restoration tests. |
| TUI-002 | MUST support keyboard-only navigation, search, theme switching and no color. | Replay key paths, compare glyphs in both themes and assert reset colors with NO_COLOR. |
| TUI-003 | MUST preserve Calendar, terminal cleanup, redirected help, one-line JSON, exit codes and demo isolation. | Existing CLI and screen tests, PTY interrupt and panic checks, demo with network, keychain and subprocess traps. |
| TUI-004 | MUST keep drafts and streaming replies isolated and support multiline input, pickers, mentions, slash commands and interrupt. | Interleave two chats, paste, late replies, disabled choices and Esc in reducer tests. |
| TUI-005 | MUST preview the outgoing handoff and require approval after every edit. | Match approved payload to fake enqueue input, assert zero calls on cancel, oversize or read only. |
| TUI-006 | MUST display remaining quota, counts, flags and reasons accurately. | Snapshot two windows, weekly only, aggregate, unknown, stale and disabled fixtures. |
| TUI-007 | MUST exclude disabled or capped lanes at every start. | Table-test below, equal and above the remaining floor, failed samples, changed flags, pinned, auto and continuation cases with a fake dispatcher. |
| TUI-008 | MUST use runner commands for toggles and enqueue and reconcile replies by job. | Capture argv and private file lifecycle, simulate lock contention, duplicate keys, log rotation, continuation and final-only receipt. |
| TUI-009 | MUST limit ScholarCal traffic to documented operations and protect credentials and terminal output. | Fake server asserts paths and scopes. Inject redirects, echoed synthetic secrets and split ANSI escapes. Inspect rendered cells and child environment. |
| TUI-010 | MUST review potential writes before submission and preserve request identity. | Assert zero POSTs before consent, one on double Enter, same UUID on replay, new UUID after edit and no automatic workflow retry. |
| TUI-011 | MUST offer Confirm and Reschedule per clash without vetoing a booking. | Drive two clashes, a new 409, changed time, preapproval on/off and a successful forced retry. Inspect UUID and force flag. |
| TUI-012 | MUST distinguish pending, proposal, completion, partial coverage and undo outcomes. | Fake replies for clarification, running, conflict, completed, 207 and 410 plus both coverage warnings. |
| TUI-013 | MUST satisfy all four release budgets and isolate blocking work. | Run the measurement matrix above and audit worker boundaries. |
| TUI-014 | SHOULD support mouse selection and scrolling. | Compare pointer and equivalent keyboard transitions, repeat with mouse disabled. |
| TUI-015 | SHOULD preserve reading position during streamed updates. | Scroll up, append chunks, resize and verify the anchor and End behavior. |
| TUI-016 | MUST reproduce the source motion deterministically. | Generate twice in separate directories and byte-compare both outputs with the committed module. Check both sizes, all 44 delays and composited reference frames. |
| TUI-017 | MUST show an interactive branded splash and respect motion settings. | Snapshot 80×24 at time zero in truecolor and NO_COLOR, including cell colors and caret. Check Braille, sidebar and wide bounds. With a fake clock verify skipped ticks, immediate typing, idle stop and zero ticks for each opt-out. Repeat TUI-013 during playback. |
| TUI-018 | MUST require consent for coordination setup and verify the hub. | Fake executables capture cwd and argv. Cover missing Node, existing state, decline, read only, failed install, retry, init and status. Assert no unapproved writes, no dispatch and no probes in demo. |
| TUI-019 | MUST support structured runner reads and legacy state safely. | Compare versioned JSON and legacy file fixtures. Reject bad versions, partial reads and invalid samples. Assert no direct state writes. |

TRM-001–007 and TRM-011 apply throughout. Retain TRM-008–010 as cross-repository and release obligations. Check generated Rust and TypeScript types against OpenAPI in CI, verify checksums for macOS, Windows and Linux and in the installer, and test installation docs against published packages. This design does not claim those deliverables have shipped.

## Build plan

| Phase | Modules and ownership | Exit check |
| --- | --- | --- |
| 2 · Shell and demo lanes | Under `crates/scholar/src/screen/` add `shell.rs`, `layout.rs`, `sidebar.rs`, `palette.rs`, `theme.rs`, `lanes.rs`, `demo_lanes.rs` and `inspector.rs`. Compose existing draw/state Calendar with navigation, empty home and agenda. Simulate lane controls only in clearly marked demo mode. | Keyboard tour at both sizes, theme snapshots, intact Calendar and first-frame baseline. No real runner writes. |
| 3 · Chat and actions | Add `screen/chat.rs`, `composer.rs`, `cards.rs`, `handoff.rs`, `inbox.rs` and `workers.rs` under screen, plus `crates/scholar/src/runner.rs` for the hub adapter. Add `crates/scholar-core/src/proposal.rs` for clash decisions and extend live/actions.rs to retain structured conflict details. Reuse free, booking, session and demo adapters. | Complete mock journeys, fake API and runner fault tests, full performance matrix. Gate live enqueue on trustworthy capacity data. |

## Decisions needed (owner)

| Choice | Suggested direction | Status |
| --- | --- | --- |
| Tokio or worker threads? | Start with bounded worker threads and channels to reuse the blocking client and worker-owned Rc state. Revisit Tokio if measured concurrency requires it. | recommended default, not confirmed |
| Hub only or remote SSH control? | Hub only for v1. The runner already reaches remote workers. Remote control would also need authenticated state and log access. | recommended default, not confirmed |
| Which chat destinations? | ScholarCal scheduling assistant plus configured Codex, Claude and Gemini lanes through the runner, including restricted auto routing. | recommended default, not confirmed |
| Which themes? | Midnight by default, Daylight on request, NO_COLOR always wins. | recommended default, not confirmed |
| How long should history last? | Keep TUI transcripts and enable reasons in memory for the session. Runner history remains on the hub. | recommended default, not confirmed |
| How long should overlap consent last? | Off on launch. Explicit opt-in lasts this session and only covers overlap approval. | recommended default, not confirmed |
| How should the mascot move? | Play the source GIF once on entry, then hold the icon. Respect motion and color opt-outs. | recommended default, not confirmed |
| How should Lanes install coordination? | Offer explicit setup on the hub in phase 3. Keep the npm runner behind the CLI and defer a Rust port. | recommended default, not confirmed |
