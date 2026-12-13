# Manage tabs and spaces from the window

Today a tab in the title bar has no close button, and these actions are gated
`Pending` in `crates/core/src/keys.rs`, so they do nothing: `tab.next`,
`tab.prev`, `tab.rename`, `tab.select_1..9`, `space.next`, `space.prev`,
`space.rename`, `space.select_1..9`, `pane.go_up`, `pane.go_down`. Branch
`feat/tabs-spaces`, on `main` at 0831c5f.

## Goal

Each tab of the title bar has a close button (hover or active, with an
accessible label). The tab and space keys switch what is shown, locally, like a
click does. F2 and a double click rename a tab, Shift+F2 and a double click
rename a space, inline: Enter commits, Esc cancels, an empty name is refused.
`pane.go_*` moves the focus between panes. Every action that now works leaves
`Gate::Pending`.

## Facts read before planning

- `docs/core-contract.md:493`: core has `workspace.rename` and `tab.rename`
  (`protocol::types::WorkspaceRename`, `TabRename`, both `{id, name}`). "No
  call closes a workspace or a tab". So a space cannot be closed: that part of
  the brief is skipped. A tab closes by closing its panes (`pane.close`); core
  drops the tab with its last pane (`frame/actions.rs` `close_tab`).
- `pane.go_left` and `pane.go_right` are also `Pending` today (`keys.rs:126`,
  `:133`), not working as the brief assumed. They share one function with up
  and down, so all four are done here.
- The title bar tabs have no click handler at all, and `titlebar::Tab` has no
  id. Events carry the index; the frame maps it to the id of the shown space.
- `Selection::pick_tab` / `pick_space` already do what a click on the sidebar
  does; the new keys reuse them. The "shown" spaces are `Tree::shown()` (named
  ones, then `bg` when it holds a tab); a space with no tab cannot be shown.
- `Node::neighbour` (`core/workspace.rs`) already finds the pane beside another
  one for `pane.swap_*`; moving the focus is the same lookup, minus the move.
- Every key reaches `FrameView::on_key` before the terminal, so an open rename
  can take typed text there and stop the key.
- The TitleBar board draws no close button. To keep the visual test, the button
  is drawn over the tab's right edge and only on hover (opacity), taking no room.
- `bg` is core's synthetic space, named by the app: it cannot be renamed.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure navigation and the rename editor in `core::nav` | testable without GPUI | Logic in the views |
| Tab and space keys are `Gate::Open`; rename and `pane.go_*` are `Gate::Model` | switching is local; rename is a core call, the layout is core's | Gating all on the model |
| The new frame code lives in `frame/tabs.rs` | small diff in `actions.rs` and `keys.rs`, sibling branches edit both | Adding to `actions.rs` |
| Close a tab = `pane.close` for each of its panes | core has no tab close; same path as `tab.close` | A made-up call |
| The close button shows on hover only, over the tab's edge | the TitleBar board stays pixel-equal | A permanent x that widens the tab |
| The rename is typed through `on_key` and drawn in the tab or row | no text-input widget exists yet | A new input element |

## Tasks

1. RED `crates/core/tests/nav.rs`: `next_and_prev_wrap_inside_the_space`,
   `select_n_is_one_based_and_bounded`, `spaces_skip_the_ones_with_no_tab`,
   `go_moves_to_the_pane_beside`, `a_rename_trims_and_refuses_empty`. GREEN
   `core::nav`. Commit `feat(nav): add tab and space navigation and the rename editor`.
2. RED `crates/core/tests/keys.rs`: the actions of this slice are enabled
   (`Open` with no model, `Model` only with it). GREEN: flip the gates. Commit
   `feat(keys): enable the tab, space and pane focus actions`.
3. RED `crates/app/tests/host.rs`: `tab_keys_switch_the_tab_shown`,
   `space_keys_switch_the_space_shown`, `pane_go_moves_the_focus`. GREEN
   `frame/tabs.rs` (switching, focus). Commit `feat(workspace): switch tabs, spaces and panes by key`.
4. RED `host.rs`: `closing_a_tab_from_the_bar_closes_its_panes`,
   `a_tab_has_a_close_button_with_a_label`. GREEN title bar events and button.
   Commit `feat(titlebar): add a close button to each tab`.
5. RED `host.rs`: `renaming_a_tab_sends_the_name_on_enter`,
   `escape_cancels_a_rename`, `an_empty_name_is_not_sent`,
   `renaming_a_space_sends_workspace_rename`. GREEN `Cmd::Rename*`, the editor
   in `frame/tabs.rs`, drawing in title bar and sidebar, F2 and double click.
   Commit `feat(workspace): rename tabs and spaces inline`.

## Safety

The only new core calls are `tab.rename` and `workspace.rename`, sent on the
background executor like the other commands; `command` already times out. No
disk write.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Done when

All five tasks are green, the gate commands pass, and the PR says what was
skipped (closing a space: core has no call).

## Result

Done, 2026-12-13.

- `core::nav` holds the pure logic (tab and space cycling, select-N, pane
  focus, the rename editor); `frame/tabs.rs` wires it. Tab and space keys are
  `Gate::Open`; rename and `pane.go_*` are `Gate::Model`.
- Each title-bar tab has a close button (hover only, drawn over the edge so the
  board's tab width holds) that closes the tab's panes; the bar's tabs are
  clickable now too.
- F2 / Shift+F2 / double click rename a tab or space inline (`tab.rename`,
  `workspace.rename`); Enter commits, Esc cancels, an empty name is refused.

Deviations and gaps:
- No close for a space: core has no call for it.
- `pane.go_left` and `pane.go_right` were `Pending` too; fixed with the other two.
- The close button is not visible on the active tab without hover (the board
  draws none); the label is always set.
- `palette.rs::enter_runs_the_selection` read the registry's first enabled
  actions by name; it now derives them.
- Pane focus uses the first/last pane of the neighbouring subtree, not the
  geometrically nearest one (same lookup as `pane.swap_*`).
- Not driven in the real GUI (no osascript allowed); covered by host tests.
