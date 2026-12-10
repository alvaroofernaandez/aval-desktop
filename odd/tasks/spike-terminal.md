# Plan: spike #3, a GPUI window over one core PTY

Owner request (2026-12-10): "en base al artifact del diseño y las issues y
todo el plan hecho procede a empezar con rust y gpui a hacer aval-desktop".

## Goal

Issue #3, the only `status:ready` issue and the first of the MVP milestone.
Prove that a GPUI window can drive one real core PTY fast enough to replace
Herdr, and pin GPUI, the terminal library and the toolchain. Every later issue
builds on that pin.

## Inputs

- Issue #3 (spec), `docs/build.md`, `docs/core-contract.md` sections 2-10,
  ADR 0001 and ADR 0002.
- `aval` on the `PATH` (`aval dev`, commit `8f7b3c5`), no core running.
- rustc 1.97.1 installed; `docs/build.md` names 1.100.0 as the pin to check.

## Tasks (branch `feat/spike-terminal` from `main`, one commit each)

PR 1 of the chained split in #3: the spike app and its measurements.

1. **Cargo project.** `spike/` with its own `Cargo.toml` and `Cargo.lock`.
   Try `gpui-pre =0.3.16` (the `gpui-kit 0.13.0` line) first, fall back to
   `=0.3.11`. Record which builds, and on which rustc.
2. **Client.** A throwaway client in `spike/src/client.rs`: socket path rule,
   `hello`, `subscribe` (replay true), `run`, `send`, `ls`, `kill`, line
   framing with no line cap. Test against a fake unix socket in a temp dir.
3. **Emulator feed.** `alacritty_terminal::Term` fed off the UI thread.
   RED first: a replay chunk that ends inside an escape sequence must leave
   the grid unchanged.
4. **Window.** A GPUI window that paints the grid, sends keys with `send`,
   resizes with `stty cols C rows R`, scrolls the scrollback. Paint only
   changed rows.
5. **Bench.** `spike/src/bench.rs` and `cargo run --release -- bench`: JSON
   with p50 and p95 key-to-paint, `yes` 10 s and `cat` 100 MB throughput,
   idle memory with 1 and 8 terminals, frame time, binary size.
6. **Measure.** Run the bench on macOS, record the numbers and the build
   status per platform in the PR body. Herdr numbers follow the method of #3.

PR 2 (ADR 0003 and the docs edits) and PR 3 (aval ADR 0011 amendment) follow
after PR 1 is reviewed.

## Risks

- `gpui-pre` may not build on rustc 1.97.1: install the toolchain it needs
  and record it.
- The `stty` resize hypothesis may fail: record it, point at aval#410.
- Key-to-paint needs GPUI calls for frame end and key injection that are not
  verified: the spike names them or measures from the app side and says so.

## Out of scope

- `crates/`, the workspace (#30), the protocol crate (#31), the kept bench
  harness (#33). `spike/` is deleted by #33.
- Push and PRs, until the owner asks.

## Result (PR 1, macOS only)

Machine: Mac16,1, Apple M4, macOS 26.5.1, on AC. Build: release, Rust 1.100.0,
`gpui-pre 0.3.16` with `runtime_shaders`. Command: `cargo run --release -- bench`
from `spike/` (3 runs, commit d7f5d1c). The bench window uses
`inactive_frame_interval: None`, because a window started from a background shell
does not become key and GPUI caps inactive windows at 30 fps.

| Measure | Run 1 | Run 2 | Run 3 | Median |
|---|---|---|---|---|
| key-to-paint p50 (ms) | 3.2 | 25.0 | 4.3 | 4.3 |
| key-to-paint p95 (ms) | 6.0 | 25.4 | 25.0 | 25.0 |
| `yes` 10 s: draws per s | 179 | 57 | 36 | 57 |
| `yes` 10 s: MiB/s received | 38.6 | 43.9 | 75.6 | 43.9 |
| `yes` 10 s: layout p95 (ms) | 1.66 | 0.30 | 0.31 | 0.31 |
| `cat` 100 MB: MiB/s | 108 | 75 | 90 | 90 |
| idle RSS, 1 terminal (MiB) | 77.7 | 78.1 | 77.5 | 77.7 |
| idle RSS, 8 terminals (MiB) | 209.7 | 177.6 | 131.9 | 177.6 |
| binary (MiB) | 10.9 | 10.9 | 10.9 | 10.9 |

Findings:

- Core is not the bottleneck: key to echo fed is p50 0.2 ms; layout is under 2 ms.
- The spread is GPUI's macOS frame source: a demand-driven `CADisplayLink` that
  pauses when the window is not visible or not active. A notify only wakes it
  then. Runs 2 and 3 hit that state while the machine was in use; run 1 is the
  window-visible case. A clean number needs a run with the window frontmost
  and untouched.
- Resize via `stty` works only at a shell prompt and echoes into scrollback:
  core needs a resize method (G2, aval#410).
- Key-to-paint ends when the scene is built, not at GPU present.

Not run: Linux and Windows builds (not tried), Herdr comparison (needs the
screen-recording method of #3), key-to-paint during the flood (the bytes mark
cannot separate the echo from `yes` output).
