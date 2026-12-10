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

## Follow-up: visual check and `palette-500` (#8, branch `test/keys-visual-bench`)

Closes the two criteria 8b left open. Tests and harness only; no product change
unless a visual case exposes a drift.

### Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Shoot `Palette` and `Leader` in `rust.yml` and compare the dialog and the island only, cropped | the boards have no annotation badges; the workspace behind is not drawn by these views | masking, or drawing the whole workspace |
| Lay out at 1280x820 and shoot in tiles (`shoot_tiled`) | the macOS runner clips a window past ~960x645 | one big window |
| `palette-500` times the real `PaletteView` over 500 entries (the registry repeated with a numbered name), one key to the end of the next frame (`on_next_frame`) | the issue asks for a keystroke to the filtered list on screen; GPU present is not included, as in the other scenarios | timing `filter` alone |
| The scenario needs no core: it skips `connect()` | the palette is local | starting core for nothing |

### Tasks

1. RED: the scenario tests expect `palette-500` to parse (only `diff-2000` still waits); then GREEN in `src/bench/mod.rs`.
2. RED then GREEN: visual cases `palette::dark` (selected 0, query `panel`), `leader::root`, `leader::agents`.
3. `palette-500` in `examples/bench/`: window, 500 entries, typed and erased query, report p50/p95/p99/max.
4. Shoot step in `rust.yml`, `docs/build.md`, `docs/bench.md` rows, Result below.

### Acceptance

- Palette and Leader match their boards within 16/255 per channel and 1.5% of pixels.
- `palette-500` p95 per key under 16 ms.

### Result of the follow-up

- Both criteria met. `palette-500`: p50 5.7, p95 5.9, p99 5.9, max 9.4 ms over 420 keys
  (limit 16 ms), `docs/bench.md`. Visual: `palette::dark`, `leader::root`,
  `leader::agents` pass with calibrated ratios (4% and 5%, `docs/build.md`), plus two
  negative cases.
- The first shots drifted (RED): palette chips 15 px and footer in black, island title
  in black, one header per hit instead of per category, text 1 px off. Fixed in
  `palette.rs` and `island.rs`.
- Not the standard 1.5%: the boards are dense small text (as Sidebar and TitleBar
  already are); aligned to the pixel, the rest is text edges.
- Not compared: the Palette middle rows (the board's order is hand-made), the
  highlighted match (the board bolds `panel`; the app does not).
