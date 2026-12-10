# App life: quit guard, reopen, update, missing folder (#37)

Issue #37, milestone v0.5.0. Board: `design/canvas/AppLife.dc.html`.

## Goal

The app protects running work on quit and on closing a working pane, lets the
user reopen the last closed pane, offers updates, and handles a missing folder.

## Size and split (chained PRs, each under about 400 changed lines)

- **1 `feat/app-life-01-quit`:** `crates/core/src/app_life.rs`: quit summary
  from `ls` and `agents` fixtures, quit and close-pane dialog requests built on
  `dialogs`, copy keys. No GPUI.
- **2 `feat/app-life-02-reopen`:** closed-pane stack (reopen plan: cwd and
  command) and missing-folder resolution, in core.
- **3 `feat/app-life-03-update`:** update state machine with a fake feed, 6 h
  cache, skipped version, SHA256SUMS check, in core. State fields in `state.json`.
- GPUI views (pill, toast, card, Ajustes > App) and the quit hook: not in these
  PRs; they need the dialog host of `feat/dialogs-05-*` (reported as open).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure functions over `ls` and `agents` inputs | Testable with fixtures, no GPUI | Reading the live tree |
| Quit body says it keeps running ("Seguirán en marcha en aval") | MVP never stops core | The board's "se detiene todo" (owner decides later) |
| Quit dialog is destructive-styled with Cancel first | Cancel focused, Enter safe | Primary focused |
| Time and network enter as inputs | Core has no clock or I/O | Real feed in core |

## Tasks

1. RED `crates/core/tests/app_life.rs::quit_summary_counts_running_work`, then
   zero counts means no dialog, request shape, close-pane decision.
2. RED reopen stack and missing folder.
3. RED update machine and checksum mismatch.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.

## Result of the first three PRs

Merged: `app_life.rs` (quit summary, `quit()`, `close_pane()`, `ClosedStack`,
`reopen_plan()`, `resolve_folder()`) and `update.rs` (machine, cache, checksum),
PRs #104-#106. The views were left for the dialog host, now merged (#103, #107).

## Follow-up: views and wiring (PRs 04-07)

Issue #37 gives no feed URL or asset names (settled by #38), so there is no
real network check, download or install: a plain function stub feeds the
state machine, and the real check stays out until #38 settles it (stated in
the PR).

- **04 `feat/app-life-04-quit`:** Cmd+Q, the menu Quit and the window close go
  through `app_life::quit()` with `ls` and `agents` read from core; the dialog
  shows in the host; "Salir" quits, Cancel and Esc stay. Closing a working pane
  goes through `close_pane()`; "Detener y cerrar" sends `kill` for the listed
  terminals. The `pane.close` action stays gated (aval#409) but its confirm
  path is wired and tested.
- **05 `feat/app-life-05-reopen`:** action `pane.reopen` (Alt+Cmd+T) in the
  registry and the palette ("Reabrir el panel cerrado", disabled when the
  stack is empty), the 6 s toast, the missing-folder card.
- **06 `feat/app-life-06-update`:** the title-bar pill with its four states,
  Ajustes > App, the four failure cards, fed by the stub.
- **07 `feat/app-life-07-visual`:** visual cases against the AppLife board.

### Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Stub feed, no network | No URL in the issue; #38 owns the assets | Guessing GitHub endpoints |
| Shared files edited additively | Another agent works on the docked card | Refactoring frame.rs |
| Quit logic as a plain function over core replies | Testable without a window | Logic inside the view |
