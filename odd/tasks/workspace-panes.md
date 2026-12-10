# Terminals in the window panes (#4)

Issue #4, milestone v0.5.0 · aval desktop MVP. The window frame (3c) draws
empty pane boxes; `TerminalView` (4b) is standalone. This step joins them.

## Goal

Each pane box of the active tab hosts a `TerminalView` on the pane's core
terminal, so typing in a pane reaches the shell, and a click on a pane focuses
it (local focus and the frame's focused border).

## Facts read before planning

- `Tree` tab `panes` is `BTreeMap<pane id, Terminal>`; the terminal id is `Terminal.id`
  (`crates/core/src/workspace.rs:27-45`). `FrameModel::new` builds one `PaneBox` per pane
  (`crates/app/src/features/workspace/frame.rs:178-185`), with the pane id but not the terminal id.
- `window::follow` rebuilds `FrameModel::new(&ws, None, None)` on every update and calls
  `FrameView::set_model` (`window.rs:20-31`): any focus kept in the model is lost per update.
- `FrameView` is built with `FrameView::new(model, theme)` by the visual harness
  (`tests/visual.rs:732,864`); it must stay valid without a socket.
- `TerminalView::open(socket, id, theme, font_size, cx)` returns `Result` but needs a
  `Context<Self>`, so it cannot fail inside `cx.new` (`terminal/view.rs:75-95`).
  It focuses itself on click (`view.rs:127`) and does not stop the click propagating.
- `wire::open` connects synchronously and sends keys through a writer thread (`wire.rs:27-70`).
- Core's resize call is gap G1 (`view.rs:158`); terminals keep core's default size.
- The sidebar rows have no click handlers (`sidebar.rs`), so switching tabs is not cheap.
- `workspace::start()` reads the settings; the socket comes from `socket_path` (`mod.rs:26-41`).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `PaneBox` carries `terminal`, the core terminal id | The view opens by terminal id; the pane id is a layout name | Looking the terminal up again in the tree |
| A pure `panes::plan(have, want)` returns what to open and what to drop | The keep/open/drop rule is tested without GPUI | Testing it through windows |
| `FrameView` owns `HashMap<terminal id, Entity<TerminalView>>` and syncs it in `set_model` | A view keeps its screen and connection across tree updates | Re-opening each update |
| A terminal that fails to open is logged and its box stays empty | One dead terminal must not break the window | Failing the window |
| `FrameView` keeps the focused pane and re-applies it over each new model (`panes::focus`) | `follow` builds models with no focus | Threading focus through `follow` |
| Opening is enabled by `FrameView::with_core(socket, font_size)`; `new` opens nothing | The visual scenes keep empty boxes | Mocking a core in visual tests |
| A pane click sets focus; the next render moves GPUI focus to its terminal | Render has the `Window`; `set_model` does not | `cx.defer` with a window handle |
| `TerminalView::spawn` (wire first, entity after) | An open failure becomes a `Result` | Panicking in `cx.new` |
| Sidebar tab selection is not done | The rows have no handlers; it is a sidebar change of its own | Mixing it into this branch |

## Tasks

1. RED `crates/app/tests/panes.rs::plan_keeps_opens_and_drops`: `plan(["t1","t2"], ["t2","t3"])`
   opens `t3`, drops `t1`; same sets change nothing; duplicates in `want` open once.
   GREEN `features/workspace/panes.rs::plan`.
2. RED `a_pane_box_names_its_terminal` (`tests/frame.rs`) and
   `wanted_lists_the_active_tabs_terminals`: a `PaneBox` has `terminal`;
   `panes::wanted(&model)` lists them in column order. GREEN `PaneBox.terminal`, `panes::wanted`.
3. RED `focus_moves_the_focused_border`: `panes::focus(&mut model, "main.p2")` leaves
   exactly that box focused; an unknown pane changes nothing and returns false.
   GREEN `panes::focus`.
4. Wiring (no unit test, GPUI): `TerminalView::spawn`, `FrameView` entities, click handler,
   render focus, `window::open` passing the socket and font size. Covered by the existing
   visual cases staying green (no socket, empty boxes) and the manual run.
5. Manual run against an isolated core.
6. Result section, checks, commit per task.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p aval-desktop --test visual`, `scripts/check-docs.sh`.

## Out of scope

- Resize to core (G1), split and close of panes (G2), restart (G3), scrollback.
- Switching the active tab from the sidebar; reopening a terminal that failed to open.

## Result

- `panes::{plan, wanted, focus}` (pure, `features/workspace/panes.rs`); `PaneBox.terminal`;
  `TerminalView::spawn` (fallible entity); `FrameView::with_core`, a view per terminal,
  click focus, render moves GPUI focus; `workspace::start()` returns `Started`.
- RED seen on assertions: `plan_keeps_opens_and_drops` (empty plan), `wanted_lists_...`
  and `focus_moves_the_focused_border` (stubs).
- Checks: fmt ok, clippy ok, `cargo test --workspace` 220 passed 0 failed (incl. harness=false
  binaries), visual 20 passed 0 failed 26 skipped, check-docs ok.
- Manual (isolated core, own HOME/XDG): the window showed the shell prompt in the pane;
  typing `echo hi` + Enter through osascript reached the shell (echoed, `hi` printed;
  seen in the pane on the next launch, which replays that terminal). The first screenshot
  right after Enter showed the echo and a new prompt without `hi`: not reproduced, unverified why.
- Not done: sidebar tab selection (no click handlers), reopen after a failed open (retried each
  tree update, warns), resize/split/close/restart/scroll. Dead terminals stay in the tree.
- Click-to-focus is wiring only, checked by build, not by a test or the manual run.
