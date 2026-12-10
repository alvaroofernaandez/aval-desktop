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
