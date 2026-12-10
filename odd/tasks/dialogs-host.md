# Dialogs, part two: hosting, decision queue and docked card (#36)

Issue #36, milestone v0.5.0. Continues `odd/tasks/dialogs.md` (models and the
dialog view are merged). Chained PRs, each under about 400 changed lines.

## Goal

The window hosts dialogs over its scrim and gives focus back to the opener;
blocked agents show in a decision queue (⌘J) and a docked card.

## Split

- **A `feat/dialogs-04-visual` (PR #100):** the visual case passes at the
  standard 1.5% limit. The shared comparer gets a mask (rectangles it ignores)
  and the case masks the ten numbered badges the Modals board draws.
- **B `feat/dialogs-05-host`:** `FrameView` hosts the Settings dialog (opener:
  `app.settings`, now enabled) and any `DialogView` request over one scrim;
  closing returns real GPUI focus to the element that opened it.
- **C `feat/dialogs-06-queue`:** action `decisions.next` (⌘J) in the keys
  registry; the 380 px queue panel from `DecisionQueue`, built on
  `decisions::Queue`.
- **D `feat/dialogs-07-card`:** the docked card: pending, receipt, stale and
  reconnecting states; answers disabled ("Disponible con aval 0.7") until
  aval#412 lets us send them.

## Facts read before planning

- Badges: 18 px circles at known board positions (measured with headless
  Brave); the anatomy dialog is the crop (74, 505, 520, 330) of `Modals/dark`.
- `Palette` is the hosting precedent: an entity child of `FrameView`, a
  subscription closes it and sets `focus_pending`.
- `app.settings` is gated `Pending` in `keys.rs`; the Settings dialog exists.
- Core has no `ui.*` methods (aval#412): answers stay behind the model.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Mask rectangles are in crop coordinates and drop out of the total too | the ratio stays "share of the visible area" | a looser limit |
| Settings is the real opener | it exists today and is a modal | the quit confirm (#37) |
| The opener's focus handle is kept by the frame | real GPUI focus returns, testable in a window | a model-only focus list |
| Answers use the `titlebar.unavailable` copy and a disabled button | same pre-gap pattern as the title-bar buttons | hiding the card actions |

## Tasks

1. A: RED `compare::mask_ignores_its_rectangles` fails on its assertion, GREEN
   `compare_masked`; the dialog case passes at 1.5%.
2. B: RED `crates/app/tests/` hosting case: open settings, Esc, focus is back
   on the opener. GREEN the host in `frame.rs`.
3. C: RED registry test for `decisions.next`, then the panel rows from the
   queue. D: RED card state tests, then the view and its visual cases.

## Safety

No new call to core. Nothing sends keystrokes to an agent before aval#412.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.
