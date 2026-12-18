# Benchmarks

The harness kept from spike #3 (#33). One scenario per run:

```sh
cargo run --release -p aval-desktop --example bench -- <scenario>
```

Each run writes `target/bench/<scenario>.json` with `scenario`, `commit`,
`date`, `machine`, `unit`, `samples` (the sample count), `p50`, `p95`, `p99`,
`max` (nearest rank) and `extra` (scenario-specific numbers). Add one row per
scenario to the table below for every recorded run.

## Scenarios

| Scenario | Sample | Target |
| --- | --- | --- |
| `key-to-paint` | 1 000 keys into `cat`, one per 20 ms: the key-down handler to the end of the paint of the first frame that shows the echo. GPU present not included. | p95 under 16 ms (ADR 0003) |
| `flood` | `yes` for 10 s: the gap between frames. A gap over two 60 Hz frames (33.3 ms) is a dropped frame. | no dropped frames |
| `launch` | 10 launches: spawning the process to the first frame laid out with a `cat` terminal attached. Core is already running. | usable window under 1 s (#4) |
| `palette-500` | The real palette over 500 actions (the registry repeated, numbered), the query `revisar` typed and erased 30 times: each of 420 keys from `dispatch_keystroke` to the end of the paint of the next frame. GPU present not included. No core needed. | p95 under 16 ms per key (#8) |
| `diff-2000` | The review view over an in-memory diff of 2 000 rows (no core, no terminal). The open: before the window opens, while the session loads the rows, to the end of the first paint. The move: 400 `j` keys, each from `dispatch_keystroke` to the end of the paint of the next frame. GPU present not included. | open under 200 ms and p95 per move under 16 ms (#6) |
| `idle` | 30 s of process CPU, one sample per second (`ps -o time=`, delta over the wall time), with an animation-capable window on screen (a still LED, an idle dot field) and nothing animating. The shared clock must not be running (`extra.clock_running` is `false`). No core, no terminal. | mean within +0.5 percentage points of the value before the motion work (#25) |
| `table-10000` | The agent's table panel in the real frame over 10 000 in-memory rows (3 columns), scrolled from the top to the end in steps of 25 rows: each of 399 steps from `scroll_to_item` to the end of the paint of the next frame. Only the visible rows are built. GPU present not included. No core, no terminal. | p95 per step under 16.7 ms (#15) |

## How to run

- Release build, on a machine with nothing else heavy running.
- Run it from a terminal in front: the bench window must be the active window
  (`extra.window_active` must be `true`), or GPUI's inactive cap skews the
  numbers.
- The harness connects, or starts core, the way the app does. The runs
  below used `aval` v0.6.0 with its own `XDG_STATE_HOME`.

## Results

All times in ms.

| Date (UTC) | Commit | Machine | Scenario | Samples | p50 | p95 | p99 | max | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-10 12:06 | ad63034 | Mac16,1, Apple M4, macOS 26.5.1 | `launch` | 10 | 155.7 | 164.8 | 164.8 | 164.8 | |
| 2026-12-10 12:06 | ad63034 | Mac16,1, Apple M4, macOS 26.5.1 | `key-to-paint` | 1 020 | 4.0 | 6.4 | 6.5 | 23.3 | window active, 0 unmatched keys |
| 2026-12-10 12:06 | ad63034 | Mac16,1, Apple M4, macOS 26.5.1 | `flood` | 1 627 | 5.6 | 11.1 | 14.6 | 22.3 | 162 fps, 0 dropped, 48.8 MiB/s, layout p95 6.2, peak RSS 154 MiB |
| 2026-12-10 18:58 | 8ebce14 | Mac16,1, Apple M4, macOS 26.5.1 | `palette-500` | 420 | 5.7 | 5.9 | 5.9 | 9.4 | 500 actions, median of three runs (p95 5.8, 5.9, 5.9); the floor is the wait for the next frame |
| 2026-12-13 09:49 | 73ee1b4 | Mac16,1, Apple M4, macOS 26.5.1 | `diff-2000` | 400 | 4.7 | 7.0 | 10.3 | 13.5 | 2 000 rows, move = one `j`; open 59-71 ms in three runs (limit 200); a first cold run opened in 295 ms on a loaded machine (load 29) and is not the figure; moves p95 5.9, 9.6, 7.0 |
| 2026-12-13 | 7f5e83b | Mac16,1, Apple M4, macOS 26.5.1 | `idle` | 30 | 0.0 | 6.5 | 7.5 | 7.5 | unit is % of one core; mean 0.94 (one start-up spike, median 0); `clock_running` false; superseded by the before and after runs below (this run counts a start-up spike) |
| 2026-12-13 | 746bea9 + idle harness | Mac16,1, Apple M4, macOS 26.5.1 | `idle` | 30 | 0.0 | 0.9 | 1.0 | 1.0 | **before** the motion work: the harness files copied onto the parent of #151, the dot field and clock removed (they do not exist there), a still LED only; mean 0.25, 0.22, 0.19 in three runs (mean of means 0.22); unit is % of one core |
| 2026-12-13 | b3da166 + cursor blink | Mac16,1, Apple M4, macOS 26.5.1 | `idle` | 30 | 0.0 | 0.9 | 0.9 | 0.9 | **after**, two runs: mean 0.22 and 0.22; `clock_running` is false in the output; the +0.5 point comparison holds (0.22 against 0.22). The scenario draws no terminal, so the cursor blink is covered by the `terminal_view` test, not by this figure |
| 2026-12-13 12:32 | 15b07d2 + the scenario | Mac16,1, Apple M4, macOS 26.5.1 | `agent-event` | 400 | 4.9 | 5.9 | 6.0 | 6.4 | 40 agents, one `agent.state` event per sample, from `Tracker::on` to the end of the paint (no GPU present, no socket read); three runs p95 5.90, 5.90, 5.90; limit 50 (#5); not recorded whether the window was key |
| 2026-12-18 | 7845e0b + the scenario | Mac16,1, Apple M4, macOS 26.5.1 | `table-10000` | 399 | 3.6 | 6.0 | 8.8 | 11.4 | 10 000 rows, step = 25 rows; median of three runs (p95 5.8, 6.0, 6.3); limit 16.7 (#15); `window_active` true |
