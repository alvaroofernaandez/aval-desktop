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
