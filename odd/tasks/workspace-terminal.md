# Workspace terminal (#4 PR 4)

Issue #4, milestone v0.5.0 · aval desktop MVP. PR 4 of five: terminal panes
and input. PR 2 (#76) linked the app to core and keeps the tree; PR 3 (the
window frame, title bar, sidebar) runs in parallel.

## Goal

One core terminal shows in the app and takes keystrokes: its output is kept
in an emulator by the seq contract, typing reaches the shell through `send`,
an exited terminal ends with "Terminado" and its exit code, and a flood
wakes the UI once per frame.

## Size and split

The whole piece is about 650 changed lines (model, wire, GPUI view), over the
400-line limit of the work-unit rule. It is split in two chained PRs:

- **4a (this plan, this PR), about 380 lines with tests:** the pure terminal
  model (`features/terminal/{keys,screen,pane}.rs`), the wire to core
  (`wire.rs`), the exit line copy. No GPUI view.
- **4b (next PR):** the GPUI pane view that paints `Pane` from theme tokens
  and sends keys through `keys::encode` and `Wired::input`; resize hook;
  `terminal.font_size`; scroll; optional bench wiring.

## Facts read before planning

- `crates/app/examples/bench/{screen,keys,terminal,view}.rs` is the spike's
  proven design: an alacritty `Term` fed by `vte::ansi::Processor` (ADR 0003
  item 6), a reader thread, a writer thread that merges queued input, a
  `dirty` flag that wakes the view once per batch (`terminal.rs:76-99`,
  `view.rs:34-41`). It is example code with spike colours; 4a moves the model
  and the wire into `src/`, 4b the view.
- `protocol::stream::TerminalStream::output` already applies the seq contract:
  `Apply::Reset` on a first output or a gap in seq, `Feed` with the unseen
  tail, `Skip` for a duplicate; `resync()` forgets the offset
  (`crates/protocol/src/stream.rs:21-45`).
- Replay can start inside an escape or a character: drop the lead-in up to the
  first newline or escape when the first output has `seq > 0`
  (`docs/core-contract.md` section 9; `examples/bench/screen.rs:48-65`).
- `terminal.resync` and `terminal.gap` both reset the emulator
  (`events.rs:34-45`; contract section 9). With `replay: true` the stream is
  lossless (`types.rs` `Subscribe { terminals, replay }`).
- No exit event exists: a `model.changed` `state` op with `pane` `tN.pane`,
  `state: exited` and `code` is the signal (contract section 8, gap G6;
  `events.rs:51-65`). Pane ids are `<terminal>.pane` (contract line 301).
- `send` takes `{id, data}` with base64 data (`types.rs:118-123`); `Connection`
  is one thread per connection, so the writer owns one and the reader another
  (`client.rs`, "Open one for the short calls, one to subscribe").
- `Keystroke` builds without an app, so key encoding is a pure function
  (`examples/bench/keys.rs`).
- `ansi.rs` already resolves cell colours from the palette (`theme/ansi.rs`);
  4b uses it, 4a paints nothing.
- Copy goes through `t(key)` and `t_with` (`docs/build.md`, Strings and i18n);
  `core/tests/i18n.rs` checks every used key exists. "Terminado" is the board
  word for done (`design/copy.md:105`).
- `alacritty_terminal` is in `[workspace.dependencies]` and a dev-dependency of
  the app; the model needs it as a normal dependency. No new crate.
- `FakeCore::serve` plays one script per accepted connection in order
  (`fake.rs:117-135`); `tests/workspace.rs` shows the pattern.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Pane` (screen, stream, exit code) is pure: `on(&Event) -> bool` says whether the screen changed | Seq, resync and exit are tested without a socket or a window | Logic inside the reader thread |
| `Screen` and `keys::encode` come from the spike, rewritten with tests | The spike proved them (ADR 0003); throwaway code is not copied as is | A fresh emulator wrapper |
| `Wired` coalesces with a `dirty` flag: the reader notifies only on the clean to dirty edge; the view clears it when it paints | One repaint per frame under a flood (issue #4) without a timer | A notify per event, or a sleep |
| The writer thread merges queued input into one `send` | Pastes and fast typing become one request | One request per key |
| The exit line is `t_with("terminal.exited", code)`: "Terminado (código N)" | The issue says "Terminado" with the exit code; the board draws no wording for the code (hypothesis: parenthesis form) | A literal in the view |
| An exit with no `code` in the event shows "Terminado" alone | `ls` has the code later (G6 fallback); a missing code is not a zero | Showing 0 |
| 4a stops before GPUI; 4b adds the view | Each PR stays under 400 lines and is reviewable | One 650-line PR |

## Tasks (4a)

1. RED `crates/app/tests/terminal.rs::keys_encode_for_the_shell`: printable
   and accented text, Enter `\r`, Backspace `0x7f`, arrows (normal and
   application cursor mode), Ctrl-letter control bytes, Alt prefix, Cmd not
   sent. GREEN `terminal::keys::encode`.
2. RED `a_replay_cut_mid_escape_starts_clean` and
   `output_seen_twice_is_fed_once`: `Pane::on` of `terminal.output` events
   with seq (replay at 4096 with a lead-in; an overlapping chunk). GREEN
   `terminal::{screen, pane}`.
3. RED `resync_and_gap_reset_the_screen` and `a_seq_gap_resets_the_screen`.
   GREEN in `Pane::on`.
4. RED `an_exited_terminal_ends_with_terminado_and_its_code`: a `state`
   `exited` change for `t1.pane` with code 137 gives "Terminado (código 137)";
   another pane's change is ignored; no code gives "Terminado". GREEN
   `Pane::exit_line` and `terminal.exited` in `es.toml`.
5. RED `typing_reaches_send_as_base64` (FakeCore: hello, `send` with the
   bytes, close): bytes typed fast reach core, merged. GREEN
   `terminal::wire::open` writer thread.
6. RED `a_flood_wakes_the_view_once_per_frame`: 500 `terminal.output` events
   from a FakeCore subscribed script produce one notification until the view
   takes the flag, and the screen holds the last line. GREEN reader thread and
   `Wired::take_dirty`.
7. Move `alacritty_terminal` to `[dependencies]`; `docs/build.md` notes the
   module. Result section, checks, commit per task.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`. `no_literals.rs` and `theme.rs` must pass.

## Out of scope

- The GPUI view, scroll, `terminal.font_size`, focus calls (4b).
- The window frame, title bar, sidebar (PR 3); resize, split, restart
  (G1/G2/G3, PR 5).
- A visual test: no board draws pane contents.
- Deleting the spike code under `examples/bench/`: the bench keeps its copy
  until 4b lets it use `src/`.

## Result

Done 2026-12-10 on `feat/workspace-terminal` (base `origin/main` at start).
4a only; 4b (the GPUI view) is left.

Evidence (macOS, M4):

- `cargo fmt --all --check`: exit 0. `cargo clippy --workspace --all-targets
  -- -D warnings`: exit 0.
- `cargo test --workspace`: 184 passed, 0 failed (`visual` counted: 17
  passed, 4 skipped).
- `cargo test -p aval-desktop --test visual`: 17 passed, 0 failed, 4 skipped.
  The 4 are the Led references missing under `design/out/` (not generated in
  this worktree); the terminal work adds no visual test.
- `cargo test -p aval-desktop --test terminal`: 11 passed. Each was RED on an
  assertion first (empty or `None` stubs; the send test failed on the fake's
  `got ... want ...` mismatch).
- `scripts/check-docs.sh`: exit 0.

Deviations:

- Size: 569 changed lines in `crates` and `docs/build.md` (about 330 of them
  tests), over the 380 planned. The module is one unit; splitting tests from
  code would break "tests with the code".
- Tasks 2 to 4 share one commit (`Pane` and `Screen` are one unit).
- `Wired::open` subscribes before it opens the `send` connection. `FakeCore`
  plays connections one at a time, so with the order reversed a script that
  waits for a request deadlocks the next `hello`. `docs/build.md` notes it.
- `Wired::join(&mut self)` exists for tests (wait for the stream to end).
- The exit text is "Terminado (código N)" (hypothesis, not on a board).
- `docs/build.md` got only the fake-order note, not a module list: its Layout
  table already names `features/terminal/`.

Left for 4b: the GPUI view (paint `Pane.screen` with `theme::ansi::Resolver`,
`terminal.font_size`, key handler calling `keys::encode` with the APP_CURSOR
mode, scroll, resize, `focus` on click), calling `take_dirty` per paint and
`notify` as `cx.notify`, and moving the bench example to `src/`.

## 4b

Branch `feat/terminal-view`, base `origin/main` (4a merged, #83). The GPUI
view of one terminal, standalone so the window frame (PR 3, in parallel) can
place it in a pane box later. This plan does not touch `features/workspace/`
or `main.rs`.

### Facts read before planning

- `core-contract.md` section 6: `focus {focused}` is the window focus hold of
  the whole app (per connection, notifications), not a terminal focus. A click
  on a pane has no call to make; the frame owns `focus`. `resize` has no
  method yet (gap G1), so the view resizes its local emulator only.
- `theme::ansi::Resolver` resolves `TermColor` to `Rgba`, one per frame;
  `Palette` comes from `theme::palette(theme, appearance)`.
- `terminal.font_size` is `core::settings::FontSize` (9 to 24 px); the font is
  the bundled JetBrains Mono (`fonts.rs`).
- The wake from the reader thread to GPUI is a `futures` unbounded channel
  drained by a `cx.spawn` task (`examples/bench/terminal.rs:99`,
  `examples/bench/main.rs:281`).
- The bench example drives a local pty through its own `Screen`, `keys` and
  `TerminalView`; those copies are not core terminals and carry spike
  colours.

### Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `paint.rs` maps `Screen` to rows of runs, backgrounds and a cursor with no GPUI types but `Rgba` | Colour, inverse, bold, wide and cursor are tested as pure data | Mapping inside the paint closure |
| `Wired::local(pane)` builds a wire with no threads and hands back the input receiver | The view is tested for keys and wake without a socket | A FakeCore in every view test |
| The view takes theme and font size as values (`TerminalView::new(wired, theme, font_size)`) | The frame owns settings and passes them; the view stays standalone | Reading the settings store itself |
| No `focus` call on click: the click only focuses the view | `focus` is the window hold, not per terminal (contract section 6) | Sending `focus` per pane |
| Scroll and resize wiring left out | Resize has no core method (G1); scroll is not in the issue list | Guessing a resize call |
| The bench keeps its spike copy | It drives a local pty with `bytes_in` counters the product view does not have | A rewrite that changes the bench numbers |

### Tasks

1. RED `crates/app/tests/terminal_paint.rs::cells_become_runs_with_resolved_colours`
   (red text, inverse, bold, default background not emitted, runs merge,
   wide spacer blank). GREEN `terminal::paint::rows`.
2. RED `the_cursor_follows_the_screen_and_hides_with_the_mode` and
   `app_cursor_mode_reaches_the_arrow_keys` (`Screen::app_cursor` after
   `ESC [ ? 1 h`). GREEN `paint::cursor`, `Screen::app_cursor`.
3. RED `terminal_view::keys_reach_the_wire_and_one_wake_per_frame`: a view over
   `Wired::local`, key down `a` reaches the input receiver as the encoded
   bytes, 500 outputs wake once until a paint takes the flag. GREEN
   `terminal::view::TerminalView`, `Wired::local`.
4. RED (GPUI, macOS, `VisualTestAppContext`) `a_view_paints_the_screen_rows`:
   a screen holding `hi` renders and the view reports the shaped row text
   `hi`. GREEN the paint pipeline.
5. Manual check against an isolated core (`examples/terminal_view.rs`); Result
   section; docs; commit per task.

### Checks

Same as 4a. `no_literals.rs` must pass: no colour literal in the view.

## Result (4b)

Done 2026-12-10 on `feat/terminal-view` (base `origin/main` `ef2d253`).

Evidence (macOS):

- `cargo fmt --all --check`: exit 0. `cargo clippy --workspace --all-targets
  -- -D warnings`: exit 0.
- `cargo test --workspace`: 180 libtest passed, plus the two custom harnesses
  `visual` (19 passed, 14 skipped for missing board references) and
  `terminal_view` (3 passed): 202 passed, 0 failed.
- `cargo test -p aval-desktop --test visual`: 19 passed, 0 failed, 14 skipped.
- `scripts/check-docs.sh`: exit 0. `no_literals.rs` passes.
- RED first: `terminal_paint` (4 tests) and `terminal_view` (3) failed against
  empty stubs, two of them on an index panic of the empty result rather than
  an assertion; the rest on assertions.
- Manual: an isolated core (temp XDG dirs), terminal `t2` running `zsh -f`,
  `examples/terminal_view t2 --type "echo hi"` printed the shown rows
  `% echo hi`, `hi`, `%`. The isolated core was stopped by pid.

Deviations:

- 698 changed lines in `crates` (about 264 tests, 60 example), over 400. One
  unit, kept whole: paint data, view and wire seam need each other's tests.
  Could be split as paint (task 1-2) and view (3-5) if review asks.
- The GPUI test runs in its own `harness = false` binary (`terminal_view`),
  as `visual` does, because the Mac platform needs the main thread.
- `futures` moved from dev to normal dependencies (already in the workspace).
- Dim named colours draw as their normal hue; the palette has one `dim` grey.
- The exit line is painted in `ansi.dim` under the cursor row.

Left: scroll (no wheel handling), resize to core (G1), `terminal.font_size`
live wiring by the frame (`set_font_size` exists), the frame placing the view,
`focus` per window (the frame's), the bench still on its spike copy (it drives
a local pty with its own counters; moving it would change the bench numbers).
