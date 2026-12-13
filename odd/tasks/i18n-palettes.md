# English catalog and aval palettes (#22, #21)

Issues: #22 (English catalog next to Spanish) and #21 (other aval palettes),
both size `m`. Spec: the two issue bodies, `design/canvas/Settings.dc.html`,
`design/copy.md`, `design/tokens.json`, aval's `internal/ui/palette_*.go` and
`internal/ui/themes/SOURCES.md` (read-only, sibling checkout).

## Goal

From Ajustes the person switches the app language (es, en) and the terminal
palette (11 choices) and the open window changes at once, no restart. Formats
(number, date, relative time) follow `language.formats` on their own.

## Facts read before planning (2026-12-13)

- `es.toml` has about 520 keys; `i18n.rs` is 53 lines: one embedded catalog,
  `t`, `t_with`, `error_text`. Nothing reads `language.app` yet.
- `settings.rs` has `Colors {Ink, Kanagawa}`, `AppLanguage {Es, En}`,
  `Formats {App, System}`. An unknown enum value makes the whole file invalid
  today (`Loaded.invalid`), so the issues' fallbacks ("unknown loads as ink",
  "unknown language is es") need a lenient read.
- The Settings board draws `Fechas y números` with two choices, "Idioma de la
  app" and "Sistema" (`Formats::App`); the issue wants `system | es-ES | en-US`.
  `app` is kept (the board draws it), the two locales are added.
- The terminal reads `Palette.ansi`; `palette(theme, appearance)` is called by
  every view with no colour-palette input. `ANSI_DARK` equals Kanagawa wave
  (tokens.json) and `ANSI_LIGHT` is the Tinta (ink) light set.
- aval's families define only `text, strong, muted, ok, warn, fail, key` per
  variant. The desktop's ten ANSI slots also need blue, cyan, violet, pink.
  Those four come from the upstream files that `SOURCES.md` names, fetched
  2026-12-13 (not hand-picked); a family with no such hue falls back to the
  Tinta rule (see Decisions).
- aval ships dark and light variants for catppuccin, tokyo-night, gruvbox,
  dracula, rose-pine, solarized, everforest, kanagawa; nord and one-dark have
  one (dark-only, as the issue says).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Active language and palette are process-wide atomics set by the app, then `refresh_windows` | Every view already calls `t()`/`palette()` in render, so one refresh repaints all in the same frame; no signature change in 30 views | Passing a catalog or palette through every view |
| Lenient enum read for `colors`, `language.app`, `language.formats` (unknown gives the default) | The issues ask for fallbacks, and an invalid file is never saved over | Keeping strict serde and refusing the file |
| ANSI slots: fg=text, cur=muted, dim=Tinta dim, green/yellow/red=ok/warn/fail from aval, blue/cyan/violet/pink from upstream | Same mapping that makes the Kanagawa dark row of tokens.json | Inventing hues |
| A value under AA 4.5 on the Tinta panel is swapped: hues to fg (cyan to dim), as the Tinta light set does; each swap commented | Issue: "the swap is noted in a comment"; aval's own "fall back to strong" | Dropping the palette |
| A hue the upstream family lacks (dracula blue, gruvbox pink, ...) uses the same Tinta fallback | No value to copy, none invented | Borrowing another family's hue |
| `Formats` keeps `app` and gains `es-ES`, `en-US` | The board draws `app`; the issue lists the locales | Removing a board option |
| The 11 choices use the existing Cards control, not a new dropdown | The dropdown is a hypothesis of ADR 0003; no component exists | Building a dropdown here |
| `en.toml` lands in one PR (data only) above 400 lines | Key parity is one test; half a catalog cannot pass it | Two half catalogs with the test off |

## Tasks (one chain, each PR under about 400 changed lines, base = the previous)

### PR 1: settings values (`feat/settings-values`, base `main`)
1. RED: `core/tests/settings.rs`: `unknown_palette_loads_as_ink`,
   `unknown_language_loads_as_es`, the eleven palette names round-trip
   (`tokyo-night`, `rose-pine`, `one-dark`), `formats` reads `es-ES`/`en-US`.
2. GREEN: `settings.rs` enums with names and lenient read. `docs/build.md`
   rows for `appearance.colors` and `language.formats`.

### PR 2: palette tables (`feat/palettes-tables`, base PR 1)
3. RED: `tests/palettes.rs`: `every_palette_passes_contrast_or_is_flagged`
   (4.5 on the Tinta panel, both modes), variant flags (nord, one-dark are
   dark-only), kanagawa dark equals tokens.json, ink equals tokens.json.
4. GREEN: `theme/palettes.rs` (tables with source comments and swaps).
   `no_literals` keeps passing: hex only in `theme/`.

### PR 3: palette live (`feat/palettes-live`, base PR 2) closes #21 if all met
5. RED: `#[gpui::test]` picks `gruvbox`: ANSI table changed, chrome colours
   did not; dark-only palette under light falls back to Tinta.
6. GREEN: active palette in `theme/`, `palette()` reads it; the Colors row
   lists the 11 choices, disabled ones show "Solo oscuro"; the frame applies
   it on `SettingsEvent::Changed`; copy keys (es) and docs.

### PR 4: format functions (`feat/i18n-formats`, base PR 3)
7. RED: `core/tests/i18n_formats.rs`: `format_number_en_us`,
   `format_number_es_es`, `format_relative_es_es`, relative en, date es/en,
   `system` resolution from an OS locale string.
8. GREEN: `Locale` and the functions in `i18n.rs`.

### PR 5: English catalog (`feat/i18n-en`, base PR 4)
9. RED: `en_catalog_is_embedded_and_matches_es_keys`, placeholder parity,
   `core.error.*` in both, `missing_key_falls_back_to_es` (with the warn line),
   autonyms identical.
10. GREEN: `en.toml`, embedded catalog, active language, fallback.

### PR 6: language live (`feat/i18n-live`, base PR 5)
11. RED: `#[gpui::test]` sets `language.app = en` and the Settings title
    changes with no new window; `language.formats` rows.
12. GREEN: `app/src/i18n/` applies language and formats and refreshes windows;
    Idioma rows; frame hooks; startup read.

### PR 7: hard-coded strings (`test/no-hardcoded-strings`, base PR 6)
13. RED: `app/tests/no_hardcoded_strings.rs` scans app sources for literal
    text in UI text calls. Fix what it finds or list it in the PR.

## Acceptance

Each issue's criteria are copied into the PR that meets them; a PR says
"Closes" only when every one is met.

## Result

Seven chained PRs (#175, #176, #177, #178, #180, #181 and this one). The palettes (#21) are
live in Ajustes for the terminal colours. The language and formats switch live (#22).
Not done: format functions are not yet called by the views (ages still use the `*.age.*`
keys, costs are not formatted), and no running window was driven by hand. The scan found no
hard-coded prose; non-copy literals are on an allow-list in the test.
