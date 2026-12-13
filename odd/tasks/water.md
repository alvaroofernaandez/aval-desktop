# Water reminder (#26)

Issue #26. Remind the person to drink water at an interval, held while an agent
is blocked, silent in quiet hours. Settings (`water.*`), the Settings rows and
the copy for Settings already exist; the scheduler, the `notify.toml` reader and
the toast/card do not. Three chained PRs.

## Goal

With `water.enabled`, a card plus a toast "Hora de beber agua" appears every
`interval_min` since the last close (or app start), never in `[dnd]` quiet
hours, held while an agent is `blocked` if `wait_for_agent`, and with reduced
motion only the card shows.

## Facts read before planning

- `settings::Water`, `WaterInterval` and the Settings Agua rows exist; the
  "Verlo ahora" button is a `Control::Button` with no action.
- Toasts (`inbox::Toasts`, `features/inbox/toast.rs`) already give 6 s, hover
  pause and a 3-stack. They are drawn with one optional action; water needs two
  buttons (Posponer, Cerrar) and is not saved to the bell.
- `notify.toml` is outside the protocol (contract sec. 11, G11): reader in one
  module, saved-sample test, marked for aval#417.
- The protocol crate has no `toml` dependency yet.
- `design/out` does not exist here: the visual check against the Water and
  Toasts renders cannot run.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure `Scheduler` in `core/water.rs`, time as `u64` ms input | deterministic tests | A timer in the view |
| Wall time as minutes of day passed in for quiet hours | local time stays an app concern | Reading the clock in core |
| Quiet hours drop the due show and advance one interval | issue rule | Delaying until quiet ends |
| `[dnd]` reader in `crates/protocol/src/notify.rs` | one module to replace by aval#417 | Reading in the app |
| Drops are a pure function of time and index | testable, reduce shows none | Random per frame |

## Tasks

1. PR 1 `feat/water-01-core`: RED `due_time_is_last_close_plus_interval`, then
   `quiet_hours_cross_midnight`, `held_while_agent_blocked`,
   `snooze_rearms_in_15_min`, `show_now_keeps_schedule`. GREEN `core/water.rs`.
2. PR 2 `feat/water-02-dnd`: RED `dnd_sample_parses` (+ missing and invalid).
   GREEN `protocol/notify.rs` and fixture.
3. PR 3 `feat/water-03-ui`: RED `reduced_motion_renders_no_drops` and card
   copy tests; GREEN `app/features/water/` (card, toast, drops), wired into the
   frame with one call, "Verlo ahora" and "Responder" (same action as cmd-J).
   i18n keys in `es.toml`.

## Safety

No core writes; `notify.toml` is read-only; a missing or invalid file means no
quiet hours; nothing is persisted.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`. Visual check against `design/out` not possible.
