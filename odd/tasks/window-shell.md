# Make the window shell usable and self-explaining

Slice `window-shell` (branch `feat/window-shell`). A live run against a fresh
core showed a black main area with no space, a silent `cmd-t`, terminals that
open in `/`, and five keys gated `Pending` in the registry.

## Goal

With no space the main area says what to do and offers "Nuevo espacio" (⌘N);
with a space but no tab it offers "Nueva terminal" (⌘T). `tab.new` with no
space creates a space (and its first tab). A new terminal opens in the focused
pane's folder, else in `$HOME`, else `/`. The sidebar and the right panel
toggle from the keys and the title-bar buttons and the choice survives a
restart (`state.json`). `window.minimize` and `app.hide` act on the window and
the app. `app.help` (⌘/) opens an overlay listing every real shortcut from the
registry, Esc closes it and the focus returns. The review (⌘⇧R) and the
decisions queue (⌘J) are in the overlay and the palette with their keys.

## Facts read before planning

- `workspace.new` makes an empty space; the app already sends `tab.new` after
  it (`frame/actions.rs` `settled`). So "tab.new with no space" is `new_space`.
- `FrameModel::new` picks the first space *with tabs*; a space with no tab
  leaves `model.space` empty, so `new_tab` also returns there. The model will
  fall back to the first shown space.
- The title bar has a `layout` button (Columns2, no handler) and a
  `right-panel` button (runs `agent.list`). The right panel is the agents panel
  (`agents_open`).
- `design/` has no board for an empty state or a shortcuts sheet. The look
  follows the tokens the app already uses (`Colors`, the palette card), so no
  board reference and no visual case is added; the host tests cover behaviour.
- `State` in `core::settings` is the `state.json` model; `store::save_inbox`
  shows the load-replace-write pattern.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure logic in a new `core::shell` (empty choice, start folder, chrome, help list) | testable without GPUI | Logic inside the view |
| `tab.new` with no space runs the `space.new` path | core's `workspace.new` is empty; the app adds the tab | A second creation path |
| Start folder: focused pane, then `$HOME`, then `/` | the brief; `/` is never a good start | Always `/` |
| `State.chrome {sidebar_hidden, right_open}` | defaults mean "sidebar shown, panel closed" for old files | A new file |
| Help list is built from `ACTIONS` minus `Gate::Pending` | no second list to drift | Hand-written copy |
| Help overlay is its own small view in `features/help/` | does not touch the palette view | Reusing the palette as a list |
| Minimize and hide call GPUI (`Window::minimize_window`, `App::hide`) | native behaviour | Faking it |

## Tasks

1. RED `crates/core/tests/shell.rs`: `empty_*` (no space, space without tab,
   a tab, only `bg`), `start_folder_*` (focused, home, empty home, none),
   `chrome_round_trips_in_state`, `help_*` (skips Pending, groups by
   category, has review and decisions with their chords). GREEN `core::shell`,
   `State.chrome`, copy in `es.toml`. Commit `feat(shell): add the empty state, start folder, chrome and help models`.
2. RED `crates/core/tests/keys.rs::shell_actions_are_real` (the five gates are
   not Pending; `agent.usage`, `git.open` stay). GREEN flip the gates. Commit
   `feat(keys): open the shell actions`.
3. RED `crates/app/tests/host.rs`: `an_empty_window_offers_a_new_space`,
   `tab_new_with_no_space_makes_a_space_first`, `a_new_terminal_starts_in_home`,
   `the_sidebar_and_right_panel_toggle_and_persist`, `help_lists_shortcuts_and_esc_returns_focus`.
   GREEN `frame/empty.rs`, `frame/shell.rs`, `features/help/`, wiring in
   `frame.rs`, `store::save_chrome`. Commits `feat(workspace): add the empty
   state and the home start folder`, `feat(workspace): toggle the sidebar and
   the right panel`, `feat(help): add the shortcuts overlay`.

## Safety

No core call is added. `state.json` writes run on the background executor.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.
