# Brand: fonts, app icon, logos and brand marks (#35)

Issue #35, milestone v0.5.0 · aval desktop MVP, size `l`. Unblocked by #9
(merged as #65, #66, #67). Three chained PRs, as the issue splits it.

## Goal

The app ships its fonts, its icon and logo masters, and the 19 brand marks,
each equal to its board, with the colour rule tested.

## Facts read before planning

- `design/canvas/Brand.dc.html` holds table `B`: 19 entries with `label`, `vb`,
  `d` (one path), `aspect`, `dark` and `light` (`null` = ink). Its props are
  `brand` (19), `size` (16), `tone` (`brand`, `mono`) and `theme`;
  `node design/tools/shoot.mjs Brand` gives 38 PNGs, `{dark,light}-{id}`, 64×64,
  tone `brand`, size 16.
- `design/canvas/AppIcons.dc.html` draws the icon inline: three 240 px variants
  (default, light, tinted, viewBox 1024) and the small tiers (64, 32, 24, 16,
  `crispEdges`). `LogoSystem.dc.html` has 9 inline SVGs (viewBox 512) and the
  "Nunca" rules.
- GPUI: `text_system().add_fonts(Vec<Cow<'static, [u8]>>)` (ADR 0003). `svg()`
  draws one colour through an `AssetSource`; the app registers none yet.
- `motion.logo_animation` already exists in `core::settings` (default true).
- `crates/app/src/main.rs` runs `|_cx| {}`: no window, no text drawn yet.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Icon and logo masters are the board's inline SVGs, extracted and checked by a test | the board is the source; nothing is redrawn by hand | redrawing in a vector tool |
| PNG sizes and `.icns` wait for #38 | the issue marks the PNG list as a hypothesis settled by #38 | exporting sizes #38 may change |
| The logo animation and its `motion.logo_animation` switch land with onboarding and About | the issue puts those screens out of scope; an animation no screen shows is code with no caller | a logo element nobody renders |
| Brand marks are embedded with `include_bytes!` behind a small `AssetSource` | no new dependency for 19 files | `rust-embed` |
| Fonts come from the official GitHub releases (rsms/inter, JetBrains/JetBrainsMono); `SOURCES.md` records release and SHA-256 | the hash test pins exactly what ships | Google Fonts builds |
| Font load is tested on macOS through `VisualTestAppContext` (family resolves after `add_fonts`); Linux checks hashes only | the Linux capture is not available (docs/build.md, Visual check) | a Linux font stack in CI |

## Tasks

PR 1 `feat/brand-fonts` (base main)

1. Download Inter 400/500/600/700 and JetBrains Mono 400/500 TTFs and both OFL
   texts into `crates/app/assets/fonts/`; write `SOURCES.md` (release, URL,
   SHA-256). Verify the licence is OFL 1.1.
2. RED `tests/fonts.rs`: every file's SHA-256 equals `SOURCES.md`; on macOS
   `fonts::load` makes `Inter` and `JetBrains Mono` resolvable. GREEN
   `src/fonts.rs` (`FILES`, `load(cx)`), called from `main`.

PR 2 `feat/brand-icon-logo` (base PR 1)

3. RED `tests/icon.rs`: the masters in `crates/app/assets/icons/`
   (`default.svg`, `light.svg`, `tinted.svg`, `tier-128.svg`, `tier-64.svg`)
   equal the board's inline SVGs (whitespace-normalised). GREEN: extract them.
4. Same for `crates/app/assets/logo/` (`master`, `dots`, `horizontal`,
   `vertical`) against LogoSystem; `README.md` lists the "Nunca" rules.

PR 3 `feat/brand-marks` (base PR 2)

5. RED `tests/brand.rs`: every `B` entry has `assets/brands/<id>.svg` with its
   `vb` and `d`; first failing test is the 3:1 rule for `claude` light on
   `panel`. GREEN: extract the 19 SVGs; `src/brand.rs` (`Brand` enum, `Tone`,
   `colour(brand, tone, theme) -> Rgba`, ink when `null` or under 3:1),
   marked `// board-colours: Brand`.
6. `brand()` element through `svg()` and the embedded `AssetSource`; visual
   cases `-- brand` for the 38 views; add `Brand` to the CI shoot step.
7. fmt, clippy, workspace tests, check-docs; Result below.

## Risks

- unverified: GPUI `svg()` rasterises a single path close enough to Chrome at
  16 px for the calibrated thresholds; if not, the threshold change is
  recorded, never loosened silently.
- unverified: Inter's release ships static TTFs under these names.

## Result

Three chained branches, nothing pushed:

- `feat/brand-fonts` (7264aad): Inter 4.1 and JetBrains Mono 2.304 embedded and
  loaded at startup; `tests/fonts.rs` checks the SHA-256 against `SOURCES.md`.
  The load test lives in `tests/visual.rs` (`fonts::load_registers_both_families`),
  not `tests/fonts.rs`: it needs the Mac platform on the main thread.
- `feat/brand-icon-logo` (eed3e82): 5 icon and 4 logo masters extracted from the
  boards; `tests/icon.rs` compares them with the board SVGs.
- `feat/brand-marks`: `src/brand.rs` (19 marks, colour kept at 3:1 on the panel
  or ink), `brands/*.svg`, the `mark()` element, `brand::Assets` registered in
  `main`, and `brand::{dark,light}` visual cases over the 38 board views.
  The macOS wordmark gets its own 5% limit (`docs/build.md`, Brand board).

Runs on macOS, 2026-12-10: `cargo test --workspace` 149 passed, 0 failed,
0 ignored (visual 17 passed, 0 skipped); clippy `-D warnings` clean;
`scripts/check-docs.sh` exit 0.

Deviation for the owner: the logo animation and `motion.logo_animation` are not
built here; they land with onboarding/About, against #35's acceptance criterion.
