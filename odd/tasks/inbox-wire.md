# Wire the inbox into the window (#10)

Issue #10, part 2: the inbox model (`core::inbox`) and the bell menu view
(`features/inbox/menu.rs`) are built and tested, but nothing feeds or mounts
them. Chained on #146 (`feat/review-mount`), itself on #144
(`feat/decisions-wire`); all three edit `workspace/frame.rs`.

## Goal

An agent that blocks, finishes or fails raises one notice in the bell; leaving
`blocked` or exiting clears it. The title bar shows the bell with its own
unread badge (apart from the decisions pill). The bell opens the menu;
`inbox.open` (leader `i`, palette) does too. Opening a notice shows the pane
and marks it read; "Marcar todo como leído" leaves "0 sin leer" and no badge.
Toasts stack bottom right (3 at most, 6 s, hover pauses, never take focus).
The list survives a restart in `state.json`.

## Facts read before planning

- Core's `focus` is `{focused: bool}` of the window, per connection
  (`docs/core-contract.md:261`). There is no call that focuses a terminal. The
  agents panel focuses a pane by picking its tab and pane in `Selection`
  (`frame.rs` `on_panel`, `PanelEvent::Show`). Opening a notice does the same,
  so no core call is made to open one. This replaces the brief's "protocol
  `focus` for that terminal".
- The roster is what `agent.state` and `terminal.exit` keep (`Tracker::on`):
  `apply_exit` drops the entry of a terminal that exits unless it is in
  `error`. So a roster diff sees every event the notice rules need, and the
  link thread, `Update` and `Workspace` stay as they are.
- A roster is resent on every event, so notices cannot be raised from a
  snapshot: a read `done` notice would count again on the next event. `blocked`
  is level based (raise when no open notice; the agent leaving clears it);
  `done` and `error` are edge based (a terminal seen with another
  `(state, since)`).
- The first roster after a connect is a snapshot, and a stale one (empty) can
  precede it. The watch raises `done`/`error` only for a terminal it has seen
  before, and clears or drops only a terminal it has seen, or one that is
  present and not blocked.
- `ui.ls` is not used: no panel feeds the bell yet (`Inbox::panel` stays for
  the decision-queue issue). The reconnect notice (`Inbox::connected`) is not
  wired here; the issue lists it, the brief does not.
- `crates/app/src/features/settings/store.rs` has `state_path`, `load_state`,
  `save_state` (atomic), unused so far; `State` has no inbox field.
- `terminal_gone` keeps an unread notice (issue: "cleared when the pane's
  terminal is gone and the notice is read"); the brief says a terminal that
  exits removes its notices. The issue rule is kept for `done` and `error`;
  the `blocked` notice goes with the agent.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `inbox::Watch` diffs the roster; no new `Update` | one place, pure, tested without GPUI | A second event path in the link thread |
| The inbox lives in `State` (`state.json`) | one file, written atomically already | A second file next to it |
| Writes go to the background executor, 2 s debounce | no I/O on the UI thread | `save_state` in a click handler |
| Opening a notice picks the tab and pane locally | core has no terminal focus call | A made-up `focus` call |
| Toast queue is a pure model with time passed in | testable without a clock or a sleep | Timers inside the view |
| `inbox.open` is `Gate::Open`, leader `i`, no chord | the board draws none | A new chord |
| A toast host view takes no `FocusHandle` | "never takes focus" holds by construction | Blurring after render |

## Tasks

1. RED `crates/core/tests/inbox.rs::watch_*`: two blocked rosters give one
   notice; `working` clears it; `done` raises once, not again on the next
   roster; a terminal gone drops its read notices and clears its blocked one;
   a first roster raises no `done`. GREEN `inbox::Watch`. Commit
   `feat(inbox): raise notices from the agent roster`.
2. RED `crates/core/tests/state.rs::the_inbox_round_trips_in_state` and
   `crates/app/tests/settings_store.rs::the_inbox_is_written_atomically_and_keeps_the_rest`.
   GREEN `State.inbox`, an atomic `save_inbox` that loads, replaces the inbox
   and writes. Commit `feat(inbox): keep the list in state.json`.
3. RED `crates/core/tests/inbox.rs::toasts_*`: a fourth drops the oldest; 6 s
   ends one; `hover` pauses and resumes with the time left; a sticky one stays;
   dismiss removes. GREEN `inbox::Toasts`. Commit
   `feat(inbox): add the toast queue model`.
4. RED `crates/core/tests/keys.rs::inbox_open_is_a_real_action`;
   `crates/app/tests/host.rs`: `a_blocked_agent_raises_one_notice_and_the_bell_counts_it`
   (badge in `titlebar.bell`, decisions untouched), `the_bell_opens_the_menu_and_opening_a_notice_focuses_its_pane`,
   `mark_all_leaves_no_badge`, `the_inbox_survives_a_restart`. GREEN: `Gate::Open`,
   `FrameView` inbox, `frame/inbox.rs`, bell click, menu in `open_anchored`,
   persistence off the UI thread. Commit `feat(workspace): mount the bell and the inbox menu`.
5. RED `crates/app/tests/host.rs`: `a_fourth_toast_drops_the_oldest`,
   `a_toast_goes_after_six_seconds_and_hover_pauses_it`,
   `a_toast_never_takes_the_focus`, `reduced_motion_shows_a_toast_at_once`.
   GREEN `features/inbox/toast.rs` and the mount. Commit
   `feat(inbox): show toasts without taking the focus`.
6. RED `cargo test -p aval-desktop --test visual toasts` (reference from the
   `Toasts` board; fails while the view is absent or off). GREEN: the toast
   look; `docs/build.md` calibration, `rust.yml` shoots `Toasts`. Commit
   `test(visual): compare the toasts with the Toasts board`.

## Safety

No core call is added: the inbox reads the roster the link already keeps. Disk
writes (`state.json`) run on the background executor.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Result

Done, 2026-12-13.

- The roster feeds the inbox through `inbox::Watch` (no new link update): two
  blocked rosters give one notice, leaving `blocked` clears it, a finish raises
  one notice and one toast.
- The bell is mounted apart from the decisions pill; `inbox.open` is a real
  action with a palette entry; opening a notice picks its tab and pane locally
  and marks it read; "Marcar todo como leído" leaves "0 sin leer" and no badge.
- Toasts: at most 3, 6 s, hover pauses, never focusable (a host test asserts the
  focused element is unchanged), reduced motion shows them whole.
- The inbox is kept in `state.json`, written atomically 2 s after a change and on
  quit, off the UI thread.
- Visual cases `Inbox` and `Toasts` (7.05%, limit 8.5%, shifted 9.91% fails).

Deviations and gaps:
- The protocol `focus` is the window's, not a terminal's, so opening a notice
  does no core call: the pane is picked locally like the agents panel does.
- `terminal_gone` keeps unread done/error notices (the issue's rule); only
  blocked ones and read ones go when a terminal exits.
- Not wired: `ui.ls` / `Inbox::panel`, the reconnect `Inbox::connected` notice,
  a sticky toast producer (the model supports and tests it), the "window is
  active" check for done toasts.
- The Toasts board's third toast (water) is out of scope (#26).
