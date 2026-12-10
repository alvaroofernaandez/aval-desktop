# Workspace tree (#4 PR 1)

Issue #4, milestone v0.5.0 · aval desktop MVP. #4 is size l and splits into
five chained PRs (issue, Out of scope). This is PR 1: the core logic. The
reconnect backoff it also names already exists as `link::Backoff` (#31), so
PR 1 is the tree only.

## Goal

`aval-desktop-core` builds core's workspace tree (spaces, tabs, panes) from
`ls` plus `model.changed`, equal to the model core itself saves.

## Facts read before planning

- `crates/core` depends on no workspace crate (`docs/build.md`). The tree has
  its own input types; the app converts the protocol types in PR 2.
- Core v0.6 has no pane, tab or workspace method (gap G1). Its only model
  events are `workspace`, `tab` and `state`. `run` creates the workspace when
  missing, named by its id, except `bg`, named "background". It then adds the
  tab `tN.tab`, named by the command joined with spaces, with the pane `tN.pane`,
  and sets the pane `alive` (aval `internal/core/api/terminals_unix.go:165-186`).
- So `ls` (id, command, state, exit code, workspace) rebuilds the whole
  pre-G1 model.
- `split`, `close`, `move` and `resize` arrive only after G1. Until then they
  mean the tree drifted.
- Core's model JSON is `{workspaces:[{id,name,tabs:[{id,name,layout,panes}]}]}`.
  `layout` is a node `{pane}` or a split `{dir,ratio,a,b}`. `panes` maps a pane
  id to its terminal `{id,cwd,command,state,exit_code,...}`
  (aval `internal/core/model/model.go`, `layout.go`). G1's `model` snapshot has
  the same shape.
- Core writes it to `snapshot.json` in its state directory on SIGTERM. The
  stop kills live terminals first, so a fixture ends only after every terminal
  has exited.
- The startup recipe applies the events queued since `subscribe` after `ls`
  (`docs/core-contract.md` section 10). Some of them are already in `ls`, so
  applying an event twice must change nothing.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Tree` deserializes from core's model JSON | The test compares with `snapshot.json`, and G1's snapshot has the same shape | A separate test-only parser |
| Fixtures recorded from a real, isolated `aval ctl serve` | The issue asks for recorded fixtures; hand-written ones would test our reading of core | Hand-written events |
| `workspace`, `tab`, `state` applied; any other op marks the tree stale | Core cannot send the others before G1; drawing them is PR 5 | Porting split, move and resize now |
| Re-applying a known `workspace` or `tab` is a no-op | The recipe replays events that `ls` already holds | Failing on a known id |

## Tasks

1. Record three fixtures from an isolated core (`XDG_STATE_HOME` and
   `XDG_RUNTIME_DIR` in a temp dir, so the owner's core is never touched):
   - `bg.jsonl`: exits with codes 3 and 137, `ls` taken in the middle.
   - `named.jsonl`: workspaces `w1` and `w2`, a terminal with a parent, a
     workspace made after `ls`.
   - `empty.jsonl`: `ls` empty first, then a spawn failure (127) and `true`.

   Each line is `{"ls":[...]}`, `{"change":{...}}` or, last, `{"model":{...}}`
   (core's `snapshot.json`). The recorder goes in
   `crates/core/tests/fixtures/workspace/record.py`, with the aval version.
2. RED `crates/core/tests/workspace.rs::tree_from_ls_and_model_changed`:
   `Tree::from_ls(ls)` plus every change, in order, equals the model, for the
   three fixtures. GREEN `crates/core/src/workspace.rs`.
3. RED then GREEN: an unknown op (`split`) marks the tree stale and leaves it
   unchanged; `from_ls` clears the mark; a state op for an unknown pane marks
   it stale.
4. Run fmt, clippy, the workspace tests and check-docs. Write the Result.

## Out of scope

- The app's socket client and startup recipe (PR 2), the window (PR 3), panes
  (PR 4), and G1/G2/G3 actions (PR 5).

## Result

Done 2026-12-10 on `feat/workspace-tree` (base `main`), nothing pushed.

Evidence (macOS, M4):

- `cargo fmt --all --check`: exit 0. `cargo clippy --workspace --all-targets
  -- -D warnings`: exit 0.
- `cargo test --workspace`: 137 passed, 0 failed, 0 ignored; `visual`: 17
  passed, 0 failed, 0 skipped.
- `cargo test -p aval-desktop-core --test workspace`: 5 passed.
  `tree_from_ls_and_model_changed` was RED on its assertion (empty tree).
- `scripts/check-docs.sh`: exit 0.

Deviations:

- The stale mark was written in task 2's GREEN, so task 3's tests had no RED
  of their own. Instead, removing `self.stale = true` fails all three, and
  accepting an unknown workspace fails the tab test.
- `Node` has only the pane leaf, and there is no `Dir`. Core cannot split
  before G1, so PR 5 adds the split node with its first test.
- There is no guard that keeps an exited terminal exited. The recipe applies
  the queued changes in order, so an exit always comes after its `alive`. A
  mutation without the guard passed every fixture, so the guard had no test.

Recorded with aval dev 8f7b3c5 (2026-12-07); CI's conformance job pins
v0.6.0. Re-record with `python3 crates/core/tests/fixtures/workspace/record.py`.
