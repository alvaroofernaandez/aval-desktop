# Hub visual gaps (#51, #20)

Two PRs, each from `main`, each closing the visual-check criterion of its issue.

## fix/hub-skills-visual (#51)
- Add the `preview` (playwright, Herramientas, probed) and `preview-used` (aval-tdd, Skills)
  scenes of the HubSkills board to the visual check, dark and light: four cases.
- Fills in `crates/app/tests/support/hub.rs`; cases in `crates/app/tests/visual.rs`.
- Limits: measured drift + about 1.5 points, as the sibling cases. If a scene differs
  because the view is wrong, fix the view, not the limit.
- Update `docs/build.md` (Hub boards).

## fix/hub-memory-visual (#20)
- The Memory board is dark only and draws a 260 px sidebar panel; the app draws the page in
  the hub. Turn `hub_memory_*` into comparisons for all, bug, decision, discovery, pattern.
- Light has no reference: stated, not invented.
- Audit the other criteria against the code and tests; add a test only where one is missing.
- Update `docs/build.md`.

## Gates
`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `scripts/check-docs.sh`, visual test with the boards shot.
