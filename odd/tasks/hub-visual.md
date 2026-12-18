# Hub page scenes in the visual check (#12, #20, #47, #48, #49, #50, #51)

Issues stay open only on the board comparison. Spec: AGENTS.md, `docs/build.md`
section Visual check, `odd/tasks/visual-check.md`.

## Goal

`cargo test -p aval-desktop --test visual hub` renders every built hub page in
dark and light from fixed fixture data (no core), writes the app image and a
diff image under `target/visual/<Board>/`, and fails a page that drifts past a
limit calibrated on today's drift. Each page's remaining differences are listed
per issue in the PR body for a human.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| One macOS-only module `tests/support/hub.rs` holds the scene, fixtures and cases | `visual.rs` is already 2400 lines | More cases in `visual.rs` |
| The scene builds `HubView` and fills its public page fields | No core, no socket, no spawned process; deterministic | Fake reads through async tasks |
| The sheet (1184x744 at 48, 56) is compared; the dimmed workspace behind it is not | The workspace is `Workspace` board territory | Full 1280x820 |
| Limits per page, calibrated on measured drift, recorded in `docs/build.md` | Whole pages differ on text edges and known gaps; the repo calibrates this way | One 1.5% limit |
| Memoria compares with the `Memory` board only by eye | That board draws the old sidebar panel, not a hub page | A pixel limit on a different layout |

## Tasks

Chained PRs, base `main` then the previous branch: `feat/hub-visual-01`
(harness, Guard, Secretos, Relay), `-02` (Backups, Decks, Notes), `-03`
(Memoria, Skills), each with docs.

1. Plan and deck.
2. Harness `support/hub.rs`; RED: a Guard scene shifted 8 px fails and the
   wrong page differs; GREEN: scenes dark and light.
3. Pages per PR, a calibrated limit each.
4. Small visual fixes found in a side-by-side, one commit each.
5. Gates, then PR bodies with the per-issue checklist.

## Not covered

Interactive scenes (dialogs, previews, hover) and the board's top search box.

## Result (PR 1, feat/hub-visual-01)

Harness plus Guard, Secretos and Relay in dark and light, with a wrong-theme
guard. Limits are measured drift plus margin (see docs/build.md, Hub boards).
Two small Relay fixes: the path on its own row, the Antes bar in the text colour.

## Result (PR 2, feat/hub-visual-02)

Backups, Decks, Notes, Skills and Herramientas in dark and light, plus Memoria
shot without a pixel compare (no hub board). PR 2 and 3 of the plan were merged
into one: the fixtures and cases fit under 400 lines together.
