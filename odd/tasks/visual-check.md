# Visual check against the board PNGs (#34)

Issue: #34 (size `m`). Spec: the issue body, ADR 0003 item 4, `docs/build.md`
section Visual check.

## Goal

`cargo test -p aval-desktop --test visual` compares a GPUI capture with a board
PNG and fails a view that drifts; later screen issues call one helper.

## Probe (2026-12-10, before this plan)

A throwaway test, deleted afterwards, settled what ADR 0003 left unverified:

- `VisualTestAppContext::new(gpui_platform::current_platform(false))` panics
  with "Mac platform not created on main thread" under the libtest harness.
  The test target needs `harness = false` and its own `main`.
- `capture_screenshot` returns "render_to_image not implemented for this
  platform" unless `gpui_platform` also has `test-support` (it turns on
  `gpui_macos/test-support`). With both features it works: a 320x200 window
  gave a 320x200 image, white at (0, 0) and `#1a1a1a` inside the block.
- The capture is at scale 1, like `shoot.mjs` (`--force-device-scale-factor=1`).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| One `harness = false` target `visual` with a small runner in `main` that takes a name filter | GPUI's Mac platform must be created on the main thread | libtest `#[test]` functions |
| Comparer cases run on every platform; GPUI capture cases only on macOS, else the runner prints a skip line | The comparer is pure; Linux cannot render (`docs/build.md`) | Skipping the whole target on Linux |
| `assert_matches_board(board, view, actual, crop)` takes the captured image | The caller owns the window; the helper only compares | Opening the window inside the helper |
| A size mismatch fails with both sizes | A wrong window size is a bug, not a drift | Resizing one image |
| `gpui` and `gpui_platform` with `test-support` as macOS-only dev-dependencies; `image` 0.25.10 (already in `Cargo.lock` through `gpui`) with only `png` | No new crate in the tree; Linux builds stay as they are | Workspace-wide features |
| No Workspace calibration and no `shoot.mjs` CI step in #34; thresholds stay 16/255 and 1.5% as constants marked unverified | No Workspace view exists yet; ADR 0003 says the first screen issue calibrates them and adds its board to CI | A fake Workspace view |

## Tasks

One PR, branch `test/visual-check`, base `main`.

1. **Plan and deck.** This file and `docs/decks/visual-check.pdf`.
2. **Comparer** (`tests/support/visual.rs`, `tests/visual.rs`). RED first,
   in-memory images: equal images pass; one block shifted by 8 px fails; a
   1.5% difference passes and just over it fails; a channel off by 16 is
   equal and by 17 differs; a crop compares only its rectangle; a size
   mismatch fails; a missing reference skips with the `shoot.mjs` command; a
   failure writes `target/visual/<Board>/<view>.diff.png` and the app image.
3. **Capture.** macOS case: a GPUI view of solid blocks, captured, matches an
   in-memory image of the same blocks and fails against the blocks shifted by
   8 px.
4. **Docs.** `docs/build.md`: the probe facts, `image` row confirmed, the
   harness and feature notes; ADR 0003 item 4 unchanged (thresholds still
   unverified).
5. **Result.** fmt, clippy, tests, check-docs; fill the Result below.

## Acceptance (from the issue)

- A view equal to its reference passes; a view with one block shifted by 8 px fails.
- A failure writes `target/visual/<Board>/<view>.diff.png`.
- A missing reference skips with the `shoot.mjs` command in the message.
- The thresholds are constants with the ADR 0003 values.
- The Linux job skips the visual tests and passes.

Not met here, by decision: the Workspace calibration and the CI `shoot.mjs`
step move to the first screen issue.

## Result

Tasks 1-5 done on 2026-12-10, branch `test/visual-check`: d6158b3, 9703133,
5253145 and the docs commit.

- RED first: `cargo test -p aval-desktop --test visual` gave 8 failed, 0
  passed against a stub that always passed; then 8 passed.
- Final run on macOS: `visual: 10 passed; 0 failed; 0 skipped`, including the
  GPUI capture case (exact match, and the 8 px shift fails).
- `cargo test --workspace` passes; `cargo clippy --workspace --all-targets -- -D warnings`
  and `cargo fmt --all --check` are clean; `scripts/check-docs.sh` exits 0.
- Not run locally: the Linux job (the capture case should print a skip line);
  CI checks it on the PR.
- Still open, by decision: threshold calibration and the CI `shoot.mjs` step,
  moved to the first screen issue.
