# desktop.log stays empty

## Goal

`desktop.log` holds `core link` at each link state and `core tree` at each
tree, as `docs/build.md` (Logs) says, at the default level.

## Root cause

- `logging::init` is correct: the subscriber is installed, the file is created
  and the default level is `info` (the existing tests cover it).
- Nothing logs at `info` on the link path. `features/workspace/mod.rs` emits
  only `tracing::debug!(?update, "core update")`, which the default filter
  drops. The `core link` and `core tree` lines the doc promises do not exist.
- Observed: the file is 0 lines while the app runs and shows "Conectado".

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `link::log(&Update)` writes `core link <state>` and `core tree` at info | The doc names these two lines; one pure place is testable | Raising the level of the debug line |
| `core tree` logs counts only (spaces, terminals, stale) | Never log contents (docs/build.md) | Debug-printing the tree |

## Steps

1. RED: `crates/app/tests/logging.rs` captures the lines of `link::log` for a
   link state and a tree; fails because no such line is written.
2. GREEN: `link::log`, called from `start` in place of the debug line.
3. Run the app against an isolated core and read `desktop.log`.
4. `scripts/check-docs.sh`.
