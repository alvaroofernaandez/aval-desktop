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
| `diff-2000` | waits for #6; exits 2 | none yet |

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
