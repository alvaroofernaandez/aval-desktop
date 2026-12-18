# Hub: Decks page (#12)

The page `hub.open_decks`: the plans of the repository with their deck chip, the PDF
opened in the system viewer, and Rehacer, Crear el deck and Revisar through the hub
runner of #46 (`hub_run`, `features/hub/runner.rs`, the dialog frame in `maintenance.rs`).

## Goal

A person opens Decks, sees each `odd/tasks/*.md` with "desfasado", "al día" or "sin
deck", opens the PDF, and rebuilds, creates or checks a deck. Nothing is rendered
natively; no webview.

## Facts read before planning

- aval main serves `decks.ls {cwd}` -> `[{name, spec, pdf|null, stale, built?}]`, sorted
  by name; `built` (RFC 3339 PDF mtime) is absent while `pdf` is null; `stale` is the
  spec newer than its PDF; `[]` without decks; `bad_request` outside a repository.
- `plan.ls {cwd}` -> `[{file: "odd/tasks/x.md", items, deck: {state: none|ok|stale,
  slides?}}]`; `stale` there is the plan modified after the spec. This is the
  plan-versus-deck field the issue waited for (aval#416): it drives "desfasado".
- Plans and decks join by file stem (`odd/tasks/x.md` and `x.deck.json`).
- CLI: `aval deck check SPEC` prints `deck: spec is valid`; `aval deck build SPEC -o PDF
  [--plan odd/tasks/x.md]` prints `deck: N slides -> pdf` and `plan: ... recorded,
  execution unlocked`. There is no JSON for `check`: Revisar shows the raw output.
- The PDF opens with `open` (macOS) or `xdg-open` (Linux), D11.
- Board `Decks.dc.html`: slide preview and thumbnails are dropped from the issue (out of
  scope, needs a rasteriser). Kept: plan list, chips, file facts, empty state, slide
  types list, the three views.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Chip: no PDF is `sin deck`; with a PDF, `plan.ls` stale or `decks.ls` stale is `desfasado`, else `al día` | either one means the PDF is out of date | trusting only `stale` of `decks.ls` |
| Reads in their own `DeckReads` | #49 and #50 grow `Reads` in parallel | two more fields on `Reads` |
| Types in `crates/protocol/src/types.rs` | `protocol/src/hub.rs` does not exist; hub requests live there | a new module |
| `hub_decks.rs` holds the join, chip rules, argument builders and output readers | pure, tested without a window | logic in the view |
| Crear el deck is disabled when the plan has no spec | the spec is written by an agent (aval-plan-deck); hypothesis of the issue | writing a spec ourselves |
| Rehacer and Crear run at once in a Tty job, in the space's folder; exit 0 reads again | no confirm drawn; one path for every write | a second runner |
| Revisar runs `aval deck check` when opened and shows its raw output | no JSON; the issue says so | parsing errors into a list |
| The build steps list of the board is not drawn | the CLI gives no per-step events | inventing steps |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-decks-01`: plan, deck, protocol types and `hub_decks.rs`.

- [ ] **T1** RED `hub_decks::tests::stale_deck_gets_the_desfasado_chip`; GREEN `join` and `Chip`.
- [ ] **T2** RED a plan without a PDF is `sin deck`, a deck without a plan is not listed; GREEN.
- [ ] **T3** RED argument builders of check and build; GREEN `check_args`, `build_args`.
- [ ] **T4** RED protocol decodes `decks.ls` and `plan.ls` samples; GREEN `DecksLs`, `PlanLs`.

PR 2 `feat/hub-decks-02`: reads, the page, Abrir PDF, empty and error states.

- [ ] **T5** RED host case: opening Decks reads both methods, lists plans with chips; GREEN `DeckReads`, page.
- [ ] **T6** RED empty, error with Reintentar, needs-newer-core; GREEN.
- [ ] **T7** RED `open_command` per platform and a PDF that is missing disables Abrir PDF; GREEN.

PR 3 `feat/hub-decks-03`: Rehacer, Crear el deck and Revisar through the runner.

- [ ] **T8** RED host case: Rehacer runs `deck build` with `--plan` in a Tty job, exit 0 reads again; GREEN.
- [ ] **T9** RED Crear disabled without a spec; Revisar shows the raw output; GREEN.

## Not built

Slide preview and thumbnails (out of scope in the issue), the build steps list, a
structured error list for Revisar.
