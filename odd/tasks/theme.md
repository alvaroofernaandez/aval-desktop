# Theme: tokens, AA contrast and the motion rule (#9)

Issue: #9 (size `l`, three chained PRs as the issue says). Spec: the issue
body, `design/tokens.json`, boards Tokens, Motion, Led.

## Goal

`crates/app/src/theme/` holds every colour, ANSI, motion and LED token of
`design/tokens.json` for dark and light; tests prove parity, AA contrast, zero
motion under reduce-motion and no colour literal outside `theme/`.

## Facts read before planning (2026-12-10)

- `tokens.json` groups: `color.{dark,light}` (17 each, three tints and `scrim`
  as `rgba(..)`), `ansi.{dark,light}` (10 each: `fg cur dim blue cyan green
  yellow red violet pink`), `motion` (9 entries with ms and CSS easing), `led`
  (11x9 cells, `offOpacity` .1, three sizes, six states).
- The issue names the ANSI palettes `ink` and `kanagawa`; `tokens.json` keys
  them `light` and `dark`. The table follows `tokens.json`.
- There is no 16-colour ANSI palette in `tokens.json`: 10 named colours.
- `gpui-pre` 0.3.16: `window.appearance()`, `window.observe_window_appearance`,
  `cx.window_appearance()`; `Animation::with_easing`, `.repeat()`;
  `App::reduce_motion()` and `App::set_reduce_motion()`. The macOS platform
  never calls `set_reduce_motion`: nothing reads the OS setting.
  `objc2-app-kit` 0.3.2 is already in `Cargo.lock` through GPUI.
- `aval-desktop-core` settings already have `appearance.theme`,
  `appearance.colors`, `motion.reduce`, `motion.fades`, `motion.cursor_blink`,
  `motion.logo_animation`.
- `gpui_kit` is not a dependency; `pulsating_between` is not needed: the pulse
  is `from + (to - from) * eased(t)` over `Animation::repeat`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Colours as `gpui::Rgba` consts: `hex(0xRRGGBB)`, and `alpha(0xRRGGBB, .12)` for tints and `scrim` with the exact alpha of `tokens.json` | The issue's tint ratios (7.61, 4.39, ...) need the exact alpha; 8-bit alpha gives 7.59 | `0xRRGGBBAA` rounded alpha |
| Parity test parses `tokens.json` with `serde_json` through `include_str!` | The issue's rule; the test breaks when the design changes | A build script that generates the table |
| Only the groups the issue names: colours, ANSI, motion, LED | Type, radius, size and space belong to the screen issues that use them | The whole file now |
| Faint `#5c5c5c` and ANSI comment `#727169` stay out | They are not in `tokens.json`; the design owner adds them there first | Adding board-only colours |
| Tints count as glyphs (floor 3), not text | Light `warn` and `fail` on their tint are 4.39 and 4.41, under 4.5, and the issue asserts those values | Failing the issue's own numbers |
| `no_literals` scans `crates/app/src/` only | `examples/bench` is a harness and keeps the spike's colours; tests build images | Scanning every target |
| CSS `cubic-bezier` and `steps(1,end)` easings as plain functions in `motion.rs` | GPUI's `with_easing` takes any `Fn(f32) -> f32`; ~25 lines, no crate | A new easing dependency |
| OS reduce-motion read with `NSWorkspace.accessibilityDisplayShouldReduceMotion` (objc2-app-kit, already locked) and passed to `App::set_reduce_motion` | GPUI has the flag but never sets it | Ignoring the OS |
| 16-colour mapping: hypothesis `black=win`, `white=fg`, bright variants equal to normal, `magenta=violet`; `256` cube and greys computed; settled with the owner in PR 3 | `tokens.json` has 10 colours, not 16 | Inventing new colours |
| The LED is the first view with a board, so PR 3 calibrates the visual thresholds and adds `shoot.mjs Led` to the `check` job | #34 left both to the first screen | A fake Workspace |

## Tasks

### PR 1: token table, parity, literals (branch `feat/theme-tokens`, base `main`)

1. **Plan and deck.** This file and `docs/decks/theme.pdf`.
2. **Parity.** RED first: `tests/theme.rs` reads `tokens.json` and expects
   every `color` and `ansi` key of dark and light in `theme::colors`.
   GREEN: `theme/mod.rs`, `theme/colors.rs`.
3. **Literals.** RED first: `tests/no_literals.rs` over a temp tree holding a
   literal outside `theme/`, then over `crates/app/src/` (exit 0). The
   `// board-colours: <Board>` marker exempts a file.

### PR 2: contrast and motion (branch `feat/theme-contrast-motion`, base PR 1)

4. **Contrast.** RED first: `tests/contrast.rs` lists every pair (text 4.5,
   glyph and focus 3) on every surface, dark and light, and asserts the
   issue's numbers to two decimals. GREEN: `theme::contrast` (WCAG 2).
5. **Motion.** RED first: `tests/motion.rs`: every motion token resolves to
   zero under `reduce`; durations equal `tokens.json`; easings hit their
   endpoints. GREEN: `theme/motion.rs`.

### PR 3: OS appearance, reduce-motion, ANSI resolve, LED (branch `feat/theme-appearance-led`, base PR 2)

6. **Appearance.** RED first: `theme::palette(Theme, WindowAppearance)` picks
   dark or light colours and ANSI; `system` follows the appearance. The live
   observer (`observe_window_appearance`) and the OS reduce-motion read
   (`NSWorkspace.accessibilityDisplayShouldReduceMotion` into
   `App::set_reduce_motion`) move to #4: the app opens no window and loads no
   settings yet (`main.rs` runs `|_cx| {}`).
7. **ANSI resolve.** RED first: a resolver built once from the active palette
   maps 16 named, 256 indexed (xterm cube and greys) and true colour; a test
   counts builds while resolving many cells. Owner-approved 16-colour mapping
   (2026-12-10): black `win`, bright black `dim`, magenta `violet`, bright
   magenta `pink`, white `fg`; other bright colours equal the normal ones.
8. **LED.** RED first: the 11x9 grid parsed from the Led board's dot art
   (`include_str!`) for six states and three sizes: lit cells, colour, `.1`
   off opacity, wave and fill delays. Then the `led.rs` view and visual cases
   `-- led` for `done` and `error`, dark and light, at `lg` (the other four
   states are animated, so their PNG is a mid-animation frame). Calibrate the
   thresholds on them and add `node design/tools/shoot.mjs Led` to `check`.
9. **Result.** fmt, clippy, tests, check-docs; fill the Result below.

## Acceptance (from the issue)

- A test lists every token pair and fails if any is under AA, in light and dark.
- The table equals `design/tokens.json` for dark and light.
- Switching the OS between light and dark repaints without restart.
- With OS reduce-motion on, every motion token resolves to zero duration.
- No colour literal exists outside the token table (`no_literals`).
- The 16, 256 and true-colour mapping resolves once per frame (test counts resolves).
- The LED grid matches the board for all six states and three sizes.

## Result

PR 1 (`feat/theme-tokens`): 3f30953, 55f0593, f441825. PR 2
(`feat/theme-contrast-motion`): 1209e8b, ec81ab9. Nothing pushed.

- RED first each time: `theme` 4 failed (missing keys), `no_literals` 1
  failed, `contrast` 3 failed, `motion` 3 failed; then all pass.
- `cargo test -p aval-desktop --test theme --test no_literals --test contrast --test motion`:
  4 + 3 + 3 + 4 passed. Every contrast value of the issue reproduces to two
  decimals.
- PR 3 (`feat/theme-appearance-led`): the owner approved the 16-colour mapping
  on 2026-12-10. RED first: `theme` palette 2 failed, `ansi` 4 failed, `led`
  2 failed (grid, sizes) and 1 failed (loop opacity); then all pass.
- Visual: `cargo test -p aval-desktop --test visual` gives 14 passed, including
  `led::{dark,light}-{done,error}`. At 16/255 the light LED failed at 1.52% on
  dot-edge pixels only (max channel difference 19), so `CHANNEL_TOLERANCE`
  became 24; drawing `error` over the `done` board still fails at 12.12%.
- Moved to #4: the live `observe_window_appearance` follow and the OS
  reduce-motion read; the app opens no window yet.
