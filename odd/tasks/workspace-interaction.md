# Workspace interaction: tabs, appearance, reduce motion (#4)

Issue #4, milestone v0.5.0 · aval desktop MVP. The remaining desktop-side pieces:
sidebar clicks, the live OS appearance and the OS reduce-motion setting.

## Goal

A click on a sidebar tab row shows that tab and focuses its pane; a click on a space
header shows that space; the window follows the OS light/dark change when
`appearance.theme` is `system`; `motion.reduce = system` follows the macOS setting.

## Facts read before planning

- Sidebar rows have no handlers (`features/workspace/sidebar.rs`); `SidebarView` is its
  own entity and `tests/visual.rs:345` builds it with a struct literal.
- `window::follow` rebuilds `FrameModel::new(&ws, None, None)` on every core update, so a
  selection kept only in the model is lost (`window.rs:20-31`); `FrameModel::new` already
  takes the active tab and the focused pane and falls back to the first when stale.
- Every view computes `palette(theme, window.appearance())` in `render`, but GPUI's
  `appearance_changed` only calls observers; nothing repaints (gpui `window.rs:3531`).
- `App::reduce_motion` is never set from the OS (gpui `app.rs:1518`);
  `theme::motion::should_reduce(setting, os)` is the tested rule.
- `NSWorkspace::accessibilityDisplayShouldReduceMotion` is in objc2-app-kit 0.3.2
  (feature `NSWorkspace`); the lock already has it.
- "core `focus`" for a tab means the pane click's focus: the box border and the GPUI focus
  of the terminal view (`FrameView::click`); protocol `focus` is the app-focus flag, not a pane.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Selection {tab, pane}` in `frame.rs` with pure `tab`, `space`, `pane` | The rules are tested without GPUI | Logic inside click closures |
| `Tree::first_tab(space)` in core | A space click needs "its first tab"; the tree owns that | Searching in the view |
| `FrameView` keeps the last `Workspace` (now `Clone`) and rebuilds the model from it with its `Selection` | `follow` would otherwise reset the selection | Threading the selection through `follow` |
| `SidebarView` emits `Pick` events; `FrameView` subscribes | No new field: visual scenes keep building it | A callback or weak handle in the struct |
| Appearance: observer calls `window.refresh()` only when the theme is `System` | Views already read the palette in `render` | Caching a `Palette` |
| `theme::motion::os_reduce_motion()` (macOS call, `false` elsewhere); `window::open` sets `App::reduce_motion(should_reduce(setting, os))` | The rule stays pure and tested | Calling AppKit from the rule |
| `Started` carries the `motion.reduce` setting | `open` has no other way to read it | Re-reading the settings file |

## Tasks

1. RED `crates/core/tests/workspace.rs::first_tab_of_a_space`: first tab id, none for an empty
   or unknown space. GREEN `Tree::first_tab`.
2. RED `crates/app/tests/frame.rs` selection tests: a tab pick drops the pane; a space pick
   selects its first tab and drops the pane, an unknown or empty space changes nothing and
   returns false; a pane pick keeps the tab. GREEN `frame::Selection`.
3. Wiring (GPUI, no unit test): `Pick` events, row click handlers, `FrameView` keeps the
   workspace and selection, focus moves to the shown pane. Visual scenes stay green; manual run.
4. Appearance observer (GPUI wiring; the palette rule is tested in `tests/theme.rs`).
5. Reduce motion: `os_reduce_motion`, `Started.motion`, `set_reduce_motion` in `window::open`.
6. Result section, checks, commit per task.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `scripts/check-docs.sh`.

## Result

- `Tree::first_tab`; `frame::Selection` (`pick_tab`, `pick_space`, `pick_pane`); `sidebar::Pick`
  events and row `on_click`; `FrameView::set_workspace` replaces `set_model`; appearance observer
  (only for `Theme::System`); `theme::motion::os_reduce_motion`, `Started.motion`,
  `App::set_reduce_motion` in `window::open`.
- RED seen on assertions: `first_tab_of_a_space`, the three `Selection` tests, and the
  same-tab-keeps-pane assertion.
- Checks: fmt ok, clippy ok, `cargo test --workspace` all ok (visual 20 passed 0 failed 26 skipped,
  terminal_view 3 passed), check-docs below.
- Not verified: live clicks, a live OS appearance change and the macOS setting against a real
  window/core (GPUI wiring has no unit test); the reduce-motion value is read once at start.
- A tab switch drops the other tab's terminal views (the view plan keeps only the active tab's);
  returning replays the terminal.

## Out of scope

- Collapsing a space, new space/tab, closing tabs.
- Following the OS reduce-motion setting live (read once at start).
- Per-tab remembered focus: a tab opens on its first pane.
