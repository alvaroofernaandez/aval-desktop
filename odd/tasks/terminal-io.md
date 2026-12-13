# Terminal I/O: select, copy, paste, find, zoom

Six key actions are gated `Pending` in `crates/core/src/keys.rs` and do
nothing: `terminal.copy`, `terminal.paste`, `terminal.search`, `app.zoom_in`,
`app.zoom_out`, `app.zoom_reset`. Branch `feat/terminal-io`.

## Goal

The terminal pane is usable day to day: drag, double-click and triple-click
select text with a visible highlight; Cmd-C copies it; Cmd-V pastes, with
bracketed paste when the program asked for it; Cmd-F opens a find bar over
the pane; Cmd-= / Cmd-- / Cmd-0 zoom the terminal font, and core is told the
new grid.

## Facts read before planning

- `Screen` wraps `alacritty_terminal::Term`; `TermMode::APP_CURSOR` is read, but
  `BRACKETED_PASTE` is not. `Term::mode()` already tracks mode 2004, so the
  screen only needs an accessor, with a test that feeds `ESC[?2004h`.
- `crates/core` has no `alacritty_terminal`. Pure logic there works on a small
  line model (`Cell { ch, spacer }`, `Line { cells, wrapped }`); the app adapts
  the grid to it.
- `paint::rows` reads `grid[Line(r)]` and ignores `display_offset`, and the
  view has no scroll handler: scrollback is never shown. Search that must reach
  scrollback needs the view scrolled, so rows read `Line(r - offset)` and the
  wheel scrolls.
- The view already sends its grid on every size change (`ResizeGate`); setting
  `size = None` in `set_font_size` makes the next paint re-layout and resend.
- `terminal.font_size` exists in `desktop.toml` (`FontSize`, 9 to 24, default
  13), but nothing applies a change to open terminals. Zoom persists through
  `Store::save` on the background executor, and the settings dialog change is
  applied to the views too.
- `keys::encode` returns `None` for every Cmd chord, so the frame's key path
  (`Keys::on_key` before the terminal) is where copy, paste, search and zoom run.
- The i18n catalog is Spanish only; the find bar copy goes there.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Selection, paste framing, search and zoom steps live in `core::terminal` on a plain line model | testable without GPUI or alacritty | Logic inside the view |
| Selection is kept in absolute lines (0 = oldest history line) | stays put while output scrolls | Screen-relative rows |
| Copy with nothing selected does nothing | on macOS Ctrl-C already goes to the PTY | Sending ^C on Cmd-C |
| Pasted text drops a literal `ESC[201~` when bracketed | a paste cannot end the bracket early | Sending the text as is |
| Search is case-insensitive, over history and screen | what a person expects from find | Case-sensitive match |
| The find bar is part of `TerminalView`, not a dialog | it owns keys and focus with the pane | A second overlay host |
| Zoom steps 1 px inside the existing 9 to 24 bounds and saves to `desktop.toml` | the setting exists | A new setting |

## Tasks

1. RED `crates/core/tests/terminal.rs::paste_*`: plain text unchanged, bracketed
   text framed with `ESC[200~ ... ESC[201~`, an embedded end marker removed.
   GREEN `core::terminal::paste`. Commit `feat(terminal): frame pasted text`.
2. RED `crates/core/tests/terminal.rs::zoom_*`: step up, down, bounds hold at 9
   and 24, reset gives 13. GREEN `core::terminal::zoom`. Commit
   `feat(terminal): add the zoom steps`.
3. RED `crates/core/tests/terminal.rs::selection_*`: a stream selection over
   two lines, backwards drags, wide characters not split and their spacer
   skipped, wrapped lines joined with no newline, trailing blanks trimmed,
   word and line expansion. GREEN `core::terminal::select`. Commit
   `feat(terminal): turn a selection into text`.
4. RED `crates/core/tests/terminal.rs::search_*`: matches in order with
   columns, case-insensitive, wide chars, next and previous wrap, a match
   count. GREEN `core::terminal::search`. Commit
   `feat(terminal): add the find model`.
5. RED `crates/app/tests/terminal.rs`: the screen reports mode 2004; lines of
   the screen include history with the wrapped flag; a regression that typed
   text never encodes to a control byte (the `exit` investigation). GREEN the
   `Screen` accessors. Commit `feat(terminal): read modes and lines from the screen`.
6. RED `crates/core/tests/keys.rs::terminal_io_actions_are_real`. GREEN the six
   gates flip to `Open`. Wire in the view and frame: mouse selection and
   highlight, copy and paste, find bar and scroll, zoom and persistence,
   i18n. Commits `feat(terminal): select and copy`, `feat(terminal): paste`,
   `feat(terminal): find in the pane`, `feat(terminal): zoom the font`.
7. Docs: `docs/build.md` settings note and the keys table, then the gate.

## Safety

No core call is added: paste goes through `Wired::send`, zoom through the
existing resize. The settings file is written on the background executor, and
never over an invalid file (`Store::save` refuses).

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`, and the terminal bench.

## Result

Done, 2026-12-13.

- Drag, double-click (word) and triple-click (line, wrapped lines as one)
  select with a highlight; Cmd-C copies, with nothing selected it does nothing.
- Cmd-V pastes through the input path, bracketed only after the program set
  mode 2004; `ESC` is dropped from bracketed text.
- Cmd-F opens a find bar over the pane (case-insensitive, history and screen,
  Enter / Shift-Enter, Esc gives the keys back). The view now shows scrollback
  (`paint::rows` follows `display_offset`, the wheel scrolls, typing returns to
  the bottom).
- Cmd-= / Cmd-- / Cmd-0 step `terminal.font_size` 9 to 24, re-layout every
  terminal (the next paint sends core the grid) and write `desktop.toml` off
  the UI thread. A change in the Settings dialog now applies to open terminals.
- The `exit` then "Terminado" run: no encoder path turns typed text into ^D;
  a regression test pins it (`typed_text_never_encodes_to_a_control_byte`).

Gaps: a find match lies in one line (a wrapped word is not found as one match);
no auto-scroll while dragging past the pane edge; the terminal bench needs a
live core and was not run; no frame-level test of the zoom action (it needs a
fake core that serves terminals).
