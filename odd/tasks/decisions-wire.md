# Wire the decision card to the live agents (#36)

Issue #36, milestone v0.5.0 · aval desktop MVP. Part of #36: the decision queue
and card exist and are tested, but the running window never feeds them.

## Goal

A blocked agent shows in the title-bar pill and the queue, ⌘J jumps to the
oldest one, and "Permitir", "Permitir siempre" and "No permitir" answer it
through `send` and nothing else.

## Facts read before planning

- aval#412 (G4) is closed: `agent.state` and `agents` carry `kind`, `msg` and
  `tool` on a `blocked` state (`docs/core-contract.md`, section 7 and gap G4).
  `agents::link::Tracker` already keeps them in `Roster` as a `Prompt`.
- `FrameView::set_decisions`, `set_core_connected` and `Queue::set_sendable`
  are called only by `tests/host.rs`. `answer()` records nothing unless the
  buttons are enabled, and never sends.
- A decision is keyed by pane id; the roster by terminal id. `Pane.terminal`
  and the tree's `tab.panes` join them (`FrameView::tab_of`).
- `protocol::types::SendData` is the `send` request (`data` is raw bytes).
- Which byte answers a permission prompt is the agent's own menu, not core's.
  unverified: the digits `1`, `2`, `3` of Claude Code's permission menu (yes,
  yes and do not ask again, no). No `\r`: the digit selects at once.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Roster::blocked` builds the decisions, in core | pure, tested without a window | a loop in `frame.rs` |
| `Choice::key` holds the byte, in core | one table, one test, one place to correct | literals in the view |
| The send runs on a background thread, the receipt shows after `Ok` | no receipt may claim a send that never happened; the UI never blocks | an optimistic receipt |
| A new connection per answer, `send` only | answers are rare; no state to lose on a reconnect | a shared connection with its own retry |
| `sendable` is true when the link is `Ready` and the window has a core | the buttons stay off with nothing to send to | always on |
| A failed send keeps the card pending and logs the code | the error face is undrawn (D12) and out of this PR | inventing a fail face |

## Tasks

1. RED `crates/core/tests/agents.rs::blocked_agents_become_decisions`: only
   `blocked` entries, with `kind`, `msg`, `tool` when sent, none without, a
   terminal with no pane left out. GREEN `Roster::blocked`.
   Commit `feat(agents): turn blocked agents into decisions`.
2. RED `crates/core/tests/decisions.rs::each_choice_has_its_key`. GREEN
   `Choice::key`. Commit `feat(decisions): give each answer its key`.
3. RED `crates/app/tests/host.rs::a_blocked_agent_in_the_roster_feeds_the_queue`:
   a workspace whose roster has a blocked agent shows the pill, ⌘J focuses its
   pane, and when the agent leaves `blocked` the card reads "Ya estaba
   respondida". GREEN `set_workspace` feeds `set_decisions` and
   `set_core_connected`. Commit `feat(workspace): feed the decision queue from the roster`.
4. RED `crates/app/tests/host.rs::allow_sends_the_key_and_shows_the_receipt`
   against the fake core: the script allows `hello` and one `send`, so any
   other call fails `finish()`. The buttons are on with a Ready link, and
   "Permitido una vez" shows. GREEN `decisions::send` and `FrameView::answer`.
   Commit `feat(decisions): answer a permission through send`.

## Safety

The only core method this adds is `send`, with one byte. No other call, no
text of the agent's message is logged.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`.

## Result

Done, in four commits after the plan.

- `Roster::blocked` (core) and `Choice::key` (core) are tested in
  `crates/core/tests`.
- `FrameView::set_workspace` feeds the queue, the pill and ⌘J from the roster,
  and turns a decision stale when its agent leaves `blocked`. G4 fields show
  when core sends them; without them the card says "<agent> te espera".
- `decisions::send` sends one `send` per answer; the fake-core test lets
  `hello` and that `send` through and fails `finish()` on any other call.
- The receipt shows after core took the key and closes after 3 s.

Not done:

- Core errors on answering (`not_found`, `stale`, `not_running`) are logged and
  leave the card pending; the fail face (D12) is undrawn.
- The keys `1`, `2`, `3` are unverified against a live Claude Code menu; they
  live in `Choice::key` only.
- The agent name on the card is the tab's name, as the agents panel uses.
- Visual boards: `node design/tools/shoot.mjs DecisionQueue` made the
  references; the other 40 visual cases skip without theirs. No drawing
  changed.

Verified: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
-- -D warnings`, `cargo test --workspace` (449 passed, 0 failed, 0 ignored),
`cargo test -p aval-desktop --test visual decisions` (6 passed),
`scripts/check-docs.sh`.
