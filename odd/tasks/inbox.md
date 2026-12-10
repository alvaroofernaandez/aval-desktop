# Notice inbox without duplicates (#10)

Issue #10: a bell menu that lists notices from agents and core, one row per
cause, with an unread count. Core G5 `ui.ls` (aval main) lists the open panels
after `subscribe`, since `ui.shown` is not replayed.

## Facts read before planning

- Issue #10 behaviour: a notice has the key `(agent terminal id, kind)`; a
  repeat bumps time and counter only after the notice was read or cleared; a
  `blocked` notice clears when the agent leaves `blocked`; done and error
  stay until read; 200 notices at most; `state.json` keeps them.
- `ui.ls` returns `[{id, kind, rev, payload, answered}]` in creation order.
- `decisions::Queue` is built from blocked agents; a panel answered through a
  decision card must not also be a notice.
- core `terminal.exit` (G6) and `agent.state` with `kind`, `msg`, `tool` (G4)
  are on aval main.

## Size and split

Chained PRs (aval-work-units), each at most about 400 changed lines:

- **1 `feat/inbox-01-core-model`:** pure `core::inbox` model, copy keys, tests.
- **2 `feat/inbox-02-ui-ls`:** `UiLs` request in the protocol crate, fake core
  and fixture; `ui.answer` already exists there.
- **3 `feat/inbox-03-bell-menu`:** the 380 px bell menu view and its visual
  case against the `Inbox` board.
- Later, not in this series: toasts, `state.json` persistence, wiring the link
  and the title-bar bell, `focus` on open.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Cleared notices stay hidden in the list | The counter must survive a clear | A side map of counters |
| Panels keyed by `(panel id, rev)` | `ui.ls` and a later `ui.shown` repeat one rev | Counting every event |
| An answered panel never raises a notice | The decision card already handled it | Listing it twice |
| Time is a number passed in | core never reads the clock | `SystemTime` in the model |

## Steps

1. RED: `crates/core/tests/inbox.rs::two_blocked_events_one_notice`.
2. GREEN per rule: counter, clear, unread, open, cap, panels, round trip.
3. `scripts/check-docs.sh`, `cargo test -p aval-desktop-core --test inbox`.
