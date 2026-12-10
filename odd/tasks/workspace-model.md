# Workspace model G1 (#4 PR 5)

Issue #4, PR 5: adopt core G1, now on aval main (aval#409, PRs 426, 428, 430):
the `model` snapshot with a layout tree, `pane.*`, `workspace.*` and `tab.*`.

## Goal

The window draws core's own layout tree and the person can split, close, move
and resize panes and open tabs and spaces from the keymap, the palette, the
leader and the title bar. Against an older core, nothing changes.

## Size and split

About 1500 changed lines, four chained PRs (aval-work-units):

- **1 `feat/workspace-model-01-protocol`:** request types, `seq` on
  `model.changed`, `Node::Split` and `Seq` (the gate) in `aval-desktop-core`.
- **2 `feat/workspace-model-02-link`:** startup calls `model` after `subscribe`
  (feature detect), the link follows with the gate and fetches `model` again
  on a gap or a layout change.
- **3 `feat/workspace-model-03-layout`:** the frame draws the layout tree.
- **4 `feat/workspace-model-04-actions`:** the actions leave their gate and are
  wired; `has_children` reuses the close-pane confirm.

## Facts read before planning

- aval `docs/core-protocol.md` (main): `model` -> `{seq, workspaces}`; layout
  leaf `{pane}` or split `{dir, ratio, a, b}` (thousandths for `a`); `panes`
  keyed by pane id, its `id` is the terminal id; no `tail`.
- Follow recipe: subscribe, call `model`, drop each `model.changed` whose
  `change.seq` is not above the snapshot's, call `model` again when a `seq`
  jumps by more than one.
- `pane.split` puts the new pane second at ratio 500; `pane.move` closes the
  pane and splits `target` with it; `pane.resize` grows by `delta` thousandths,
  each side keeps 50. `pane.close` answers `has_children` until `children:true`.
- `tab.new` needs an existing workspace; no call closes a workspace or a tab.
- `rename` is a model op (`workspace` or `tab` and `name`).
- An older core answers `bad_request` to `model`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Layout ops (`split`, `close`, `move`, `resize`) fetch `model` again | Core owns layout; the client never re-implements it | Applying the ops in Rust |
| `Seq` is a pure gate: skip, apply, refetch | Tested without a socket | Logic inside the link thread |
| `model` unknown (any core error) keeps the `ls` tree | Older cores keep working | Failing the connection |
| Close-tab is `pane.close` on each pane | Core has no tab close | Waiting for a new call |
| Moves go to the neighbour found in the layout tree | Needs tree walking, not geometry | Computing rects |
| New terminals use `restart:true` and the pane's cells | G3 and G2 | Core's default size |

## Tasks

1. RED `protocol/tests/types.rs` (requests serialise, `seq` parses) and
   `core/tests/workspace.rs` (`Seq`, `Node::Split`, rename); GREEN.
2. RED link tests against the fake core; GREEN.
3. RED frame model tests from a split tree; GREEN.
4. RED action tests (gates, calls, `has_children`); GREEN; manual check against
   a core built from aval main in isolated dirs.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.

## Out of scope

- Renaming from the window (needs a text prompt), pane zoom (no core call),
  drag of panes, closing spaces.
