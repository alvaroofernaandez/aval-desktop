# Keys: leader key, keymap file and palette (#8)

Issue #8, milestone v0.5.0 · aval desktop MVP. Blocked by #4 (merged). Over
400 changed lines, so it ships as two chained PRs.

## Goal

Every desktop action has an id, a default binding, a palette entry and a
place in a user keymap file, driven by a leader key and a ⌘K palette.

## Size and split

- **8a `feat/keys-core` (base main):** `crates/core/src/keys.rs` (registry,
  chords, keymap file, leader machine, palette filter), its tests, the copy in
  `es.toml`. No GPUI.
- **8b `feat/keys-palette` (base 8a):** `crates/app/src/features/keys/`: the
  palette, the leader island, dispatch of key events, the file read at start.

## Facts read before planning

- `design/canvas/Palette.dc.html` and `Leader.dc.html` give the copy, rows and
  the two leader levels (root, agents). The issue lists them verbatim.
- `docs/build.md` (Keymap overrides) says `"leader.v" = "action"`; the issue,
  later and more precise, says `action-id = "keys"`. The issue wins.
- Pane split, close and new tab need core's G1 (aval#409); the window's new
  buttons already say `titlebar.unavailable` ("Disponible con aval 0.7").
- Unbound keys already reach the terminal through `terminal::keys::encode`.
- `docs/bench.md` lists `palette-500`; it waits for #8.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| One `ACTIONS` table in core: id, category, default chord, leader path, gate | the issue wants a single registry the palette, the leader and the file share | one list per surface |
| The file value is a single chord; a rebind replaces the default chord | issue: "rebinding replaces the default" | sequences in the file (not asked) |
| Errors are collected, never thrown: the defaults stay and each bad entry is reported | issue: "defaults stay", errors show in the footer and the log | failing the whole file |
| A conflict reverts every override in it; neither action changes | issue: "neither is changed" | last one wins |
| A gate per action (`Open`, `Agent`, `Core07`, `Pending`) decides enabled | "listed but disabled" for core gaps and for features not built yet | hiding them |
| Leader and filter are pure state in core; the view only draws and forwards keys | unit tests without a window | logic inside `render` |

## Tasks

1. 8a: chords and the registry (ids unique, defaults conflict-free, every id
   in the palette list with its binding, copy keys exist).
2. 8a: keymap file (rebind, unknown id, bad key, conflict).
3. 8a: leader machine (root, level, back, cancel, unbound, disabled).
4. 8a: palette filter (fuzzy, chips, recent use, disabled last, 500 under 16 ms).
5. 8b: palette view and leader island; keys dispatched before the terminal.
6. 8b: visual check of `Palette` and `Leader` if the board PNGs allow it.

## Not in this plan

- Actions that call core for pane split, close and tabs (G1): disabled.
- The `palette-500` bench scenario in the app harness (needs the frame hook).
- Settings "Teclado" section.

## Result of 8b

- Done: palette view, leader island, key dispatch before the terminal
  (`FrameView::on_key`, capture phase), the keymap file read at start, word-jump
  sends, quit, palette and leader open. `app.settings` is gated off until a host
  opens the Settings dialog.
- Not done: the visual check of `Palette` and `Leader` (`design/out` has no
  reference images in this checkout), the `palette-500` bench scenario in the
  app harness, handlers for the other actions (they log "no handler").
- Interpretation: `j` and `k` move the palette selection while the query is
  empty; once something is typed they are letters.
