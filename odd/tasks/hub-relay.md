# Hub: Relay page (#49)

Builds on the hub shell and the runner of #46. Core side: `relay.status` and `relay.log`
(G8, aval#415, aval#476).

## Goal

The Relay page shows the state, the thresholds, the levels and the history from core. A
write (pause, resume, enable) runs the `aval` CLI in the runner and the page re-reads
`relay.status` on exit 0.

## Facts read before planning

- `relay.status {cwd?}` -> `{enabled, window, runtime, tier, source, err_pct, repo?, paused?,
  state_dir, relays, last?}`; without `cwd`, `repo` and `paused` are absent (aval
  `docs/core-protocol.md`). A relative `cwd` is `bad_request`.
- `relay.log {cwd?}` -> rows oldest first: `at, session_id, trigger, action, source,
  tokens_before, tokens_after, floor, repo` plus `relay_ms, freed_pct, quality` when measured.
  The log also holds non-relay lines (`measure`, `note`, `quality`, `plugin`); the history keeps
  the four relay triggers `boundary-commit`, `boundary-plan`, `auto-compact`, `manual-clear`.
- CLI writes: `aval relay pause | resume | enable | disable` (`aval relay --help`). `pause` is per
  project, `enable` is global. There is no CLI or core method for the handoff note, so
  its switch is drawn off and inert (the board marks it `relay.note (off)`).
- The issue's "history absent" criterion is superseded: aval#476 shipped `relay.log`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `hub_relay.rs` decodes status and log rows into plain models | pure, tested without a window | logic in the view |
| History = rows with one of the four relay triggers | the log mixes in measure lines | showing every line |
| Nivel from `action` (replace 0, steer 1, new_session 3) | `internal/relay/ladder.go` and `protocol.go`; other actions show a dash | guessing |
| `err_pct` and percents written with the es-ES decimal comma | issue: numbers in es-ES | raw floats |
| Writes are plain runner jobs with the project folder as cwd, no dialog | none destroys data and each is undone by the opposite | a dialog per toggle |

## Tasks

1. `protocol`: `RelayStatus` and `RelayLog` calls with a fixture.
2. `core`: `hub_relay` models, percent formatting, levels, history rows.
3. `app`: reads, the page, copy in both catalogs, host cases.
4. `app`: pause, resume and enable through the runner, re-read on exit 0.
