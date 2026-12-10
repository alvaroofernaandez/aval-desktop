# Settings dialog (#32 PR 3)

Issue #32, milestone v0.5.0 · aval desktop MVP. PR 1 (#60) and PR 2 (#61) are
merged. This PR 3 waited for #9 (theme, merged as #65-#67) and #34 (visual
check, #64). It is over 400 lines, so it ships as two chained PRs.

## Goal

The Settings dialog draws the five board scenes equal to
`design/out/Settings/*.png`. Every change applies at once and is saved to
`desktop.toml`.

## Facts read before planning

- `design/canvas/Settings.dc.html` is dark only. It has five scenes
  (`section`: Appearance, Language, Motion, Notifications, Water). Each is
  1280×820, with the dialog at (160, 50, 960, 720) over a dimmed Workspace.
  `shoot.mjs Settings` gives `design/out/Settings/<Scene>.png`.
- The dialog is drawn as follows:
  - Box: `raised` #141414, `border` #2e2e2e, radius 16.
  - Header: 52 px, a gear icon in `muted`, title 15/22 600, search field 240×28
    on `panel`, close button 28.
  - Nav: 220 px, rows 32 px with gap 2 and radius 8. The current row has a
    `sel` background and `fg` text; the others are `muted`.
  - Content: padding 20/24, gap 16. Section title 15/22 600, hint 12/18
    `muted`. Rows 64 px (96 for Colores), each with a bottom `border`. Row title
    13/20 500, row hint 12/18 `muted`.
  - Segmented control: 28 px on `panel`, padding 2 and gap 2, buttons 22 px with
    radius 6. The pressed button is `sel` with `fg`.
  - Switch: 32×18 with a 12 px knob. On: `fg` fill and border, `win` knob.
    Off: `strong` border, `muted` knob.
  - Stepper: "−", "13 px" in JetBrains Mono 12, "+".
  - Colour cards: 148×64 with 12 px swatches. The checked card has an `fg`
    border and a check icon.
  - Footer: 44 px, `muted` text and an `Esc` kbd.
- Each scene shows these values:
  - Appearance: Completo, Oscuro, Tinta, 13 px.
  - Language: Español, formats "Idioma de la app".
  - Motion: Sistema, and all three switches on.
  - Notifications: Sonidos off, the other two on.
  - Water: on, 45 min, waiting on.
  Language and Water differ from the defaults (formats `system`, water off), so
  those scenes use fixtures.
- The swatch colours are all tokens:
  - Tinta: `DARK.win`, `border`, `LIGHT.muted`, `strong`, `muted`, `fg`.
  - Kanagawa: `ANSI_DARK` fg, blue, violet, green, yellow, pink, red, cyan.
- Copy missing from `es.toml`:
  - the Motion section hint;
  - the hint of each row (Diseño, Tema, Colores, font size, Idioma de la app,
    Fechas y números, Reducir movimiento, Fundidos, Cursor parpadeante,
    Animación del logo, Cuando un agente termina, Avisos sin leer, Recordatorio
    de agua, Esperar si un agente te necesita, Probarlo).
- `crates/core/tests/i18n.rs::every_key_used_in_the_source_exists` scans
  literal `t("…")` calls, so views call `t` with literal keys.
- GPUI `gpui-pre 0.3.16` provides:
  - accessibility (`.role(Role::Switch)`, `.aria_label`, `.aria_toggled`);
  - `VisualTestAppContext::simulate_click` and `simulate_keystrokes`;
  - `KeyDownEvent.keystroke.key_char`.
  It has no text field element; `examples/input.rs` is 917 lines.
- Icons are Lucide stroke SVGs inline in the board: gear, search, x, sun,
  keyboard, languages, sparkle, bell, glass-water, plug and check. `svg()`
  draws them as a one-colour mask.
- `main` opens no window yet. #4 hosts the dialog (sidebar gear) and #8 binds
  the shortcut.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Two chained PRs: (A) the view and its visual check, (B) changes, saving, search, Teclado and Conexión | A alone is reviewable and proves the look | one PR of about 1000 lines |
| Lucide icons extracted from the board into `assets/ui/<name>.svg`; one `assets::Assets` serves `brands/` and `ui/` | the board is the source; one asset source per app | an icon font or hand-copied paths |
| `sections.rs` turns `(&Settings, Section)` into plain `Row` data (title, hint, control) that the view draws and search filters | search and the view need the same rows; data is unit-testable without a window | building rows inside `render` |
| The visual check renders a 1280×820 window: `win` background, the dialog at (160, 50), crop (160, 50, 960, 720) | the issue names that crop; the Workspace behind it is #4's | drawing a fake Workspace |
| A minimal one-line field (key_char, Backspace, focus) for search and `core.aval_path`; no IME, no selection | the MVP needs filtering and a path; a full editor is 900 lines | porting `examples/input.rs` now |
| `open(cx)` returns the dialog entity; the host (#4) places it, Esc emits `Dismissed` | the dialog has no window of its own on the board | a separate settings window |
| Sonidos is drawn off and inert, and "Verlo ahora" is inert | the issue says so (#417, #26) | wiring them to nothing |

## Tasks

PR A `feat/settings-dialog-view` (base main)

1. Copy: add the missing hints to `es.toml` as
   `settings.<section>.<row>.hint` and `settings.motion.hint`, verbatim from
   the board.
2. RED `tests/ui_icons.rs`: each `assets/ui/<name>.svg` equals the board's
   inline icon. GREEN: extract the icons. `src/assets.rs` serves `brands/*` and
   `ui/*`, replacing `brand::Assets`.
3. RED `tests/settings_rows.rs`: `rows(Section, &Settings)` gives the board's
   titles and hints in order for the five drawn sections, with the pressed
   option or the switch state from the settings. GREEN `sections.rs`.
4. `controls.rs` (segmented, switch, stepper, colour cards) and `dialog.rs`
   (`SettingsDialog` view: header, nav, content, footer) use tokens only, with
   roles and aria labels.
5. Visual cases `settings::{appearance,language,motion,notifications,water}`
   with the crop. Add `Settings` to the CI shoot step. Record the calibration
   for text in `docs/build.md`.

PR B `feat/settings-dialog-actions` (base PR A)

6. RED `tests/settings_search.rs`: case- and accent-insensitive filtering of
   title and hint across sections, and the empty state. GREEN `search.rs`.
7. RED: a click on a segment or switch returns the new `Settings`. Use pure
   `apply(Settings, Change)` plus a `simulate_click` test that the store file
   changes. GREEN: wire the clicks, `Store::save`, and a `Changed` event; Esc
   emits `Dismissed`.
8. Line field (`field.rs`) for search and `core.aval_path`. Then the Teclado
   section (keymap path, "Abrir archivo") and the Conexión section (status
   row, socket path, aval path field).
9. fmt, clippy, workspace tests, check-docs. Fill in the Result below.

## Risks

- unverified: Chrome and GPUI antialias Inter text close enough for 1.5% over
  the 960×720 crop. A view that fails because of text edges gets its limit
  measured and recorded, as the wordmark's was. It is never loosened silently.
- unverified: Inter line metrics (line-height 20/18/22) place text on the same
  pixel rows as Chrome.
- The line field has no IME or selection. Accented letters typed with dead
  keys may not arrive until a real editor lands (#40).

## Result
