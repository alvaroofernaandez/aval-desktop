# 0001. A GPUI app in three crates

Status: accepted (2026-12-08)

## Context

aval [ADR 0011](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0011-gpui-desktop-before-the-tui.md)
(2026-12-07) builds the desktop with GPUI, the GPU-drawn Rust UI framework.
It leaves the terminal emulation library to spike
[#3](https://github.com/alvaroofernaandez/aval-desktop/issues/3). Issue #1 was
closed for that reason. This repository still had no record of its own, and
`AGENTS.md` allows no code until it has one.

aval [ADR 0008](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0008-process-boundary-core-memory-desktop.md)
fixes the boundary. The desktop starts `aval` and speaks its versioned JSON-RPC
protocol over stdio. It never links core.

The design in [design/](../../design/README.md) is drawn for GPUI:

- the Components board maps each piece to gpui-kit;
- the Motion board gives the GPUI calls;
- the Workspace board names three crates: `core`, `protocol` and `app`.

[gentle-shell-gpui](https://github.com/Gentleman-Programming/gentle-shell-gpui)
is a shipped GPUI app with the same shape: a window that drives a backend
process over stdio. It is MIT-licensed; version 0.1.35 was read on 2026-12-08.
Its workspace has four crates:

- `app`: GPUI views and their effects (files, processes, sound).
- `core`: pure logic. It depends only on `serde`, `serde_json` and `regex`.
- `pi-rpc`: starts the backend and carries its JSONL protocol. It knows
  nothing about GPUI.
- `server`: a headless binary that keeps sessions running with no window.

It takes its components from gpui-kit 0.9.0. It tests views in headless
windows with GPUI's `TestAppContext` and emulates terminals with
`alacritty_terminal`. It uses a webview (`wry`) only for its in-app browser.

## Decision

- **Rust and GPUI**, as aval ADR 0011 decided. Components come from
  [gpui-kit](https://crates.io/crates/gpui-kit), the library the Components
  board maps to. The first code commit pins its exact version in
  `Cargo.lock`. On 2026-12-08, 0.13.0 is the latest on crates.io;
  gentle-shell-gpui ships 0.9.0.
- **One Cargo workspace with three crates**, the ones the Workspace board
  names:

  | Crate | Holds | Never |
  | --- | --- | --- |
  | `crates/core` | Pure logic: layout trees, models, rules. Unit tests. | GPUI, files, processes, the clock. |
  | `crates/protocol` | Starting `aval`, the JSON-RPC transport over stdio, the protocol types. Tests against a fake `aval`. | GPUI. |
  | `crates/app` | The binary: GPUI views, composition and effects. Tests with `#[gpui::test]`. | Protocol framing of its own. |

  `app` depends on `core` and `protocol`. Neither of those depends on any
  crate of the workspace.
- **aval's ADRs win over a board note.** The Workspace note says the protocol
  runs over core's socket. ADR 0008 says stdio, so it runs over stdio.
- **Inside `app`, one folder per feature** (`features/<name>/`), as in
  gentle-shell-gpui. No trait with a single implementation.
- **No webview for the app's own UI.** A webview is allowed only to show a
  page as it is, as the design preview board asks.
- **Spike #3 chooses the terminal emulation library**, per aval ADR 0011.
  gentle-shell-gpui ships `alacritty_terminal`.

## Rejected alternatives

- **A webview (Tauri or Wails) that reuses the boards' HTML and CSS.** aval
  ADR 0011 rejected it because the owner chose a native GPU-drawn UI. It
  would also lose the gpui-kit mapping the boards are drawn with.
- **One crate.** The pure logic and the protocol would then build with GPUI,
  and so would their tests. As crates without GPUI, they build and test on a
  machine with no display.
- **A `server` crate, as gentle-shell-gpui has.** `aval core` already keeps
  sessions running with no window (ADR 0008).
- **A crate per screen.** Nothing needs that boundary today. A folder per
  feature gives it inside `app`.

## Consequences

- The `AGENTS.md` rule "no code before the toolchain ADR" is met. The first
  code is spike #3.
- Contributors need a stable Rust toolchain. CI runs only the `docs` workflow,
  so the first code commit adds a Rust job.
- GPUI's crates are 0.x: gentle-shell-gpui pins `gpui-pre =0.3.11` for its
  tests. Exact versions are pinned and updated one at a time, with the tests
  run after each update.
- Screens are checked against the PNGs that `design/tools/shoot.mjs` renders.
  No tool compares them yet.
- The app bundles Inter and JetBrains Mono. The boards load them from Google
  Fonts.
- A call the protocol lacks is added in aval first. See "How it relates to
  aval" in the [README](../../README.md).

## Amendments

- 2026-12-08: [ADR 0002](0002-core-over-its-unix-socket.md) replaces the
  transport. `crates/protocol` speaks core's unix socket with JSON lines,
  protocol `1`, not JSON-RPC over stdio. The bullet "aval's ADRs win over a
  board note" no longer applies to the transport: the Workspace note was
  right.
