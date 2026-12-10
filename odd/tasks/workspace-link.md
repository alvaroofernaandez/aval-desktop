# Workspace link (#4 PR 2)

Issue #4, milestone v0.5.0 · aval desktop MVP. PR 2 of five: the socket
client and startup recipe in the app. PR 1 (#75) built the tree in
`aval-desktop-core`.

## Goal

The app connects to core at start (starting it when absent), builds the
workspace tree from `ls` plus `model.changed`, and keeps it current, marked
stale while the link is down.

## Facts read before planning

- `aval-desktop-protocol::link` already runs the recipe: `establish` (start
  core, poll 50 ms up to 5 s, backoff 1, 2, 4, 8 s up to 30 s, stop on
  mismatch or a foreign socket), `startup` (subscribe first, then `ls`,
  `agents`, `task.ls`, `focus`) and `SocketCore` (#31).
- `Session.events` is a `Receiver<Event>`; it ends when core closes the
  subscribed connection. `Event::ModelChanged` carries a `ModelEvent`.
- `aval-desktop-core` depends on no workspace crate, so `Tree` takes its own
  `Listed` and `Change`; the protocol's `TerminalInfo` and `ModelEvent` have
  the same fields plus a few the tree ignores (`target`, `dir`, `delta`,
  `tail`, `no_restart`).
- The protocol's `TerminalState` has `Unknown` for a state a newer core sends;
  core's `State` has no such value.
- PR 1's fixtures (`crates/core/tests/fixtures/workspace/*.jsonl`) hold the
  wire JSON of `ls` and `model.changed` and core's own snapshot.
- `protocol::fake::FakeCore` serves scripted connections in accept order.
- `main.rs` opens no window yet (PR 3).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Conversions live in the app (`features/workspace/convert.rs`) | Only the app sees both crates | Making core depend on protocol |
| The conversion test reads PR 1's fixtures with the protocol types | It proves the wire types build the same tree as core's snapshot | New fixtures |
| An unknown `ls` state becomes `Created`; an unknown change state becomes none, which marks the tree stale | `Created` is the only state that claims nothing; a state op without a state is already stale in PR 1 | A new `State` variant |
| `follow(session)` returns when the event stream ends; the reconnect loop around it is wiring | Each piece is tested where it lives (`establish` in #31, `follow` here) | One untestable loop |
| The link runs on a plain thread and sends `Update`s to the UI | `establish` blocks and sleeps; GPUI's executor must not | An async rewrite of the client |
| Connecting and reconnecting keep the last tree and mark it stale | The issue: panes keep their screen while reconnecting; the tree is stale until `ls` returns | Clearing the tree |

## Tasks

1. RED `crates/app/tests/workspace.rs::protocol_types_build_core_snapshot`:
   each PR 1 fixture read as `TerminalInfo` and `ModelEvent`, converted, equals
   core's snapshot. GREEN `convert::{listed, change}`.
2. RED `follow_builds_the_tree_until_the_stream_ends`: a `FakeCore` serves a
   subscribed script with two `model.changed` events then close, and a
   requests script with `ls`; `follow` sends the tree after the snapshot and
   after each change, then returns. GREEN `link::follow`.
3. RED `a_lost_link_marks_the_tree_stale`: `Workspace::on(Update::Link(..))`
   with `Connecting` or `Reconnecting` keeps the tree and marks it stale; a new
   `Update::Tree` clears it. GREEN `Workspace` and `Update`.
4. Wiring: `link::run` loops `establish` (with `SocketCore` from the
   settings' `core.aval_path` and `socket_path`) and `follow`, on a thread;
   `main.rs` starts it and logs each link state. No test (wiring).
5. Manual check: with core stopped, `cargo run -p aval-desktop` starts it
   (`aval ctl ls` answers) and logs `Ready`; `docs/build.md` notes it.
6. Result section, checks, commit per task.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.

## Out of scope

- The window, title bar, sidebar and core-state cards (PR 3), terminal panes
  and input (PR 4), G1/G2/G3 actions (PR 5).
- `agents`, `task.ls` and `usage` data: the agent list is #5.
