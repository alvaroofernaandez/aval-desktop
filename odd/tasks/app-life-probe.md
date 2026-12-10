# App life: the quit probe off the UI thread (#37 follow-up)

Branch `fix/app-life-quit-probe`. Part of #37.

## Problem

`Guard::running()` opens a socket to core and calls `ls` and `agents` on the
UI thread, with no timeout. A hung core freezes the window on Cmd+Q, on the
close button, on restart and on closing a working pane. `stop` (`kill`) and
`reopen` (`run`) have the same flaw.

## Plan

- The probe becomes a task on the background executor. The frame awaits it
  against a timer (`app_life::PROBE_SECS`); the window keeps drawing.
- Outcome `Found`: `Known(Running)`, `Unreachable` (core is down: nothing runs,
  quit at once, as before) or `Unknown` (no answer in time).
- `Unknown` on quit or restart shows the dialog with a line saying what runs
  could not be read. Quitting kills nothing (docs/core-contract.md section 3),
  so confirming is safe. `Unknown` on closing a pane keeps the pane: it never
  kills on a guess.
- `stop` and `reopen` run on a thread of their own; the UI never waits for them.
- A second Cmd+Q while a probe runs is ignored.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Timeout means "unknown", ask | Never quit or kill on a guess | Quit silently |
| Probe is a `Task` made from the executor | A fake core that never answers is deterministic in tests | Real blocking sockets in tests |
| Blocked thread is left to end with its socket | std sockets cannot be cancelled | Adding socket timeouts to the protocol client |

## Tasks

1. RED `crates/core/tests/app_life.rs`: `ask_quit` request shape.
2. RED `crates/app/tests/host.rs`: a silent core does not block quit, restart
   or pane close; after the timeout the dialog shows (quit, restart) or nothing
   happens (close).
3. GREEN, then fmt, clippy, tests, `scripts/check-docs.sh`.
