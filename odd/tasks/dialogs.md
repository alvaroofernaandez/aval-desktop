# Window dialogs and decision cards (#36)

Issue #36, milestone v0.5.0 · aval desktop MVP. Boards:
`design/canvas/Modals.dc.html` and `design/canvas/DecisionQueue.dc.html`.

## Goal

One dialog system draws every confirm, result and agent decision with the
same anatomy, focus rules and copy, and a decision queue lets the user answer
blocked agents.

## Size and split

The two models alone are about 700 changed lines with tests, so the work ships
as four chained PRs:

- **1 `feat/dialogs-01-model`:** `crates/core/src/dialogs.rs` (phase machine,
  one-at-a-time host with a queue, focus trap, Esc and Enter outcomes). No GPUI.
- **2 `feat/dialogs-02-decisions`:** `crates/core/src/decisions.rs` (queue
  oldest first, card states, receipts, stale) and its copy. No GPUI.
- **3 `feat/dialogs-03-view`:** the dialog view in
  `crates/app/src/features/dialogs/`, drawn over the existing scrim, with its
  visual case.
- **4 `feat/dialogs-04-decisions`:** the decision queue panel and docked card.

## Facts read before planning

- `workspace/frame.rs` already paints a scrim (`SCRIM_ALPHA`) and a banner
  card for core states; the dialog reuses the scrim.
- `settings/dialog.rs` is the modal precedent (box on `raised`, `border`).
- Core has no `ui.*` methods and no agent `kind`/`msg` yet (aval#412, G4), and
  no `has_children` (aval#409, G1). The model takes those as plain inputs;
  nothing calls core for them.
- `crates/core` is pure (no GPUI, no clock): time enters as a number.
- Copy goes through `t(key)`; `core/tests/i18n.rs` checks the keys.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| The phase machine is a `Phase::to` that returns an error on an illegal jump | The issue demands it rejects a jump; the view cannot skip a step | A free `set_phase` |
| `Host` holds the open dialog and a FIFO of requests | One dialog at a time; the second shows when the first closes | Stacking dialogs |
| Focus is a list of targets and an index inside `Host` | The trap, initial focus and return to the opener are tested without a window | Trusting GPUI focus alone |
| A destructive dialog starts on Cancel and ignores Enter | Board rule: never default, safe exit | Enter runs the primary |
| Decisions carry optional `kind`, `msg`, `tool` | Without G4 the card says "<agent> te espera" | Inventing fields |
| Time is a `u64` of seconds passed in | Core stays free of the clock | `Instant::now()` in the model |

## Tasks (PRs 1 and 2)

1. RED `crates/core/tests/dialogs.rs::phases_advance_in_order`, then
   `an_illegal_jump_is_rejected`. GREEN `dialogs::Phase`.
2. RED `a_destructive_dialog_focuses_cancel_and_ignores_enter`, Escape closes
   and returns the opener, Tab wraps both ways, a second request queues.
   GREEN `dialogs::Host`.
3. RED `crates/core/tests/decisions.rs`: oldest first, next jump, card text
   with and without G4, receipt, stale when the agent left `blocked`,
   disabled while disconnected. GREEN `decisions::Queue`.
4. Copy keys in `es.toml` for the decisions, kinds, receipts and stale lines.

## Safety

No call to core is added in PRs 1 and 2. Answering a permission is `send`
only, wired in PR 4.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`.

## Follow-up: docked card, anchored queue, visual cases (PRs 07-09)

Merged: models, `DialogView`, the host (#103), the queue panel, pill and ⌘J
(#107). Left of #36, in three chained PRs under about 400 changed lines:

- **07 `feat/dialogs-07-card-model`:** `Queue::card_view`: what the card shows
  in each state (pending, receipt, stale, reconnecting), its three answer
  buttons and why they are off. Optional `why` and `risk` lines join `kind`,
  `msg` and `tool` (empty until aval#412). Copy keys. No GPUI.
- **08 `feat/dialogs-08-card-view`:** the docked card over the bottom of the
  pane that has a decision; the buttons disabled with `titlebar.unavailable`
  ("Disponible con aval 0.7"); pending card visual cases, dark and light.
- **09 `feat/dialogs-09-queue-anchor`:** the queue panel anchored under the
  pill (board: left 744, top 40 at 1280 wide), its visual cases, and the
  stale card against the Panels board.

### Facts read before planning

- `DecisionQueue` draws, statically, the queue open and the pending card in
  the left pane; the receipt only exists after a click (interactive), so it has
  no reference image. `Panels` draws the stale row "Ya estaba respondida".
  "Reconectando…" is undrawn (D12): model and window tests only.
- The board card has a countdown ring; the PTY MVP shows the age (issue).
- Issue criteria need no light/safe/form/preview dialog variants (they are
  per-operation confirms owned by #4/#37/#6, or hub dialogs). Not done.
- `Host::overlay` centres every dialog; the queue needs a top-left anchor.

### Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| The card state is a core `CardView`, copy through `t(key)` | testable without a window | strings in the view |
| Answer buttons render disabled and a click changes nothing | no receipt may claim a send that never happened | wiring `Queue::answer` to a receipt |
| `why` and `risk` optional fields | the board card shows them; empty without G4 | dropping them from the visual case |
| Visual cases only where a board image exists | no invented references | hand-made references |

### Tasks

1. RED `crates/core/tests/decisions.rs` card view tests, GREEN `card_view`.
2. RED `crates/app/tests/` card window test (buttons disabled, click leaves the
   model alone), GREEN the card view and the dock in `frame.rs`.
3. RED anchor test, GREEN the host takes an anchor; visual cases.

### Safety

No call to core; nothing is sent to an agent before aval#412.

### Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.
