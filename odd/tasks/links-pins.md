# File:line links and pins (#16)

Issue #16, milestone Later. Four chained PRs, each under about 400 changed
lines. The desktop stays a client of core (ADR 0002): no new wire call; the
cwd of a terminal is already in the tree (`Terminal.cwd`, `ls`).

## Goal

A user of the running app Cmd-clicks (Ctrl-click on Linux) a `path:line` in
terminal output and the configured editor opens at that line. `p` over a link
and "Fijar línea" pin a reference; the "Fijados" bar keeps it until "Quitar",
across restarts, per repo root.

## Facts read before planning

- Board `design/canvas/TablePins.dc.html`: bar "Fijados" (40 px, radius 12,
  pin icon), pin chips in `mono`/`monoMeta`, button "Fijar línea", link
  tooltip "Abrir en el editor ⌘ clic · Fijar p". No `design/out/` PNGs exist
  in this checkout, so the visual check is against the board source only.
- The issue names `crates/core/src/terminal.rs`; the module is a directory,
  so the scanner is `crates/core/src/terminal/links.rs`.
- The terminal view (`features/terminal/view.rs`) already maps a pointer to a
  cell (`cell_at`), reads the lines (`Pane.screen.lines()`) and paints quads
  over the text (`marks`). A link underline and a muted "no existe" are
  extra marks and runs on top of that, not a new renderer.
- A bare `p` is a shell key. It is taken only while the pointer rests on a
  link and no other key came since; otherwise it goes to the shell. No chord
  is added to `keys.rs`, so no Linux Ctrl clash and no edit to that file.
- The login environment is `protocol::spawn::login_env`; the editor runs in it.
- The repo root of a path is the nearest ancestor of the terminal cwd with a
  `.git` entry, else the cwd itself. The table panel (#15) does not exist: row
  and table pins share the `Pin` model but no UI creates them here.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `terminal/links.rs`: `scan(line) -> Vec<Link>` by columns, pure | testable without GPUI; issue asks a hand-written scanner | a regex crate |
| `resolve(path, cwd, root, exists)` takes the `exists` predicate | pure, tests need no disk | touching the file system in core |
| `settings::editor` expands the template into argv, no shell | the issue forbids a shell | `sh -c` |
| The view emits `LinkEvent` (`Opened`/`Failed`), the frame toasts | the frame owns toasts | the view owning toasts |
| `panels.rs` holds `Pin`, `Pins` (per root) and (de)serialisation; the app writes the file atomically | core has no I/O | I/O in core |

## PRs

1. `feat/links-scanner` (core): `terminal/links.rs` scanner and resolver,
   `settings.rs` `editor.command` and `editor::argv`, `docs/build.md` row.
   Tests `scanner_finds_path_line_col` (first RED), `scanner_ignores_urls`,
   `scanner_strips_trailing_punctuation`, `editor_template_expands_without_shell`,
   resolution order tests.
2. `feat/links-open` (app): hover/underline, "no existe" muted, Cmd/Ctrl-click
   runs the editor in the login env, toast "No se pudo abrir el editor",
   i18n keys. Tests `click_on_missing_file_does_nothing`,
   `cmd_click_runs_editor_command`.
3. `feat/pins-model` (core): `panels.rs` `Pin`/`Pins`, JSON round trip per
   root, invalid file loads empty. Tests `pins_round_trip_per_repo`,
   `invalid_pins_file_is_empty`.
4. `feat/pins-bar` (app): `pins.json` store (atomic, untouched when invalid),
   the "Fijados" bar, `p` over a link, "Fijar línea", "Quitar", `docs/build.md`
   path. Closes #16 only if every criterion holds.

## Out of scope

Editing files in the app; a Settings row for the editor command; pins across
machines; the table panel that creates `row` and `table` pins (#15).
