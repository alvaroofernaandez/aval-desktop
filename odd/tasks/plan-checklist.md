# Plan checklist bound to odd/tasks (#11)

Issue #11: show the plan of an `odd/tasks` file as a live read-only view (A)
and render agent `checklist` panels the person can tick (B). Blockers #4, #36
and aval#416 are closed; G9 (aval#416) is not yet a read method in
`docs/core-contract.md`, so the app reads the run files itself (issue text).

## State on main

- No `plan` module anywhere; no consumer of `ui.shown` or `ui.ls` in the app
  (`UiShown`, `UiLs`, `UiAnswer` exist in the protocol crate only).
- No session-chip strip exists (the chips belong to a conversation view the
  PTY app does not have). The chip needs a host.

## Split (chained, each at most ~400 changed lines)

1. `feat/plan-01-core`: `core::plan` (item parser, progress, file choice,
   run merge, commit matching), Spanish copy, tests.
2. `feat/plan-02-runs`: `protocol::runs` (run-file reader, plan file watcher,
   `git log` reader; temporary, replaced by aval#416), saved samples.
3. `feat/plan-03-view`: the Plan view (read-only) and its action `plan.open`.
4. `feat/plan-04-checklist`: `core::checklist` (panel model, ticks, answer
   lifecycle with `rev`, stale states) and the checklist panel view.
5. `feat/plan-05-chip`: the "Tareas N/M" chip that opens the Plan view.
   Sizes may merge 4 and 5 or split further when a PR passes ~400 lines.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Parser and merge are pure in core | Tested without GPUI or disk | Logic in the view |
| File reading in `protocol::runs`, one module | Issue: replaced when aval#416 lands | Reading files in the app |
| The Plan view has no write path at all | "Never writes the plan file" holds by construction | A read-only flag |
| Commit match: a done item matches the newest commit whose subject names its id (`T5`) | Plan file carries no hashes | Guessing by order |

## Tests (RED first, each fails on an assertion)

- core: `parses_items_with_bold_ids_and_detail_lines` (first RED),
  `progress_counts_done_of_total`, `picks_file_with_active_run`,
  `falls_back_to_latest_with_unchecked`.
- protocol: `run_json_sample_parses`, `plan_change_is_seen_without_reload`.
- app: `ticked_answer_is_sent_with_rev`, `plan_view_has_no_tick_control`.

## Not buildable here

Visual check on macOS against `design/out/...` PNGs; a run against a real
core (fake core only).
