# Plan view: stale core runs and run.changed re-renders (#232)

Branch `fix/plan-core-runs-stale`. Follow-up of #229.

## Problem

- After a reconnect to a core without `runs.ls`, the frame keeps the old
  `core_runs`: the plan never goes back to the run files.
- `run.changed` goes through `window::follow`, which then calls
  `set_workspace` and rebuilds the whole window for a change `Workspace` ignores.

## Plan

- T1 `Update::Runs` carries `Option<Vec<RunInfo>>`; `None` (no `runs.ls`)
  clears `core_runs` and reloads the open plan from disk. The link sends it
  after every (re)connect.
- T2 `Update::Runs` and `Update::RunChanged` are routed to the plan only:
  `window::follow` skips `set_workspace` for them.

## Tests (host)

- Core runs, then `None`: the rows are the disk runs.
- A `run.changed` through `window::follow` does not notify the frame.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Option` in `Update::Runs` | One variant says "core's runs or none" | A second `NoRuns` variant |
| `continue` in `follow` after routing | `Workspace::on` ignores both updates | A render-narrowing refactor |
