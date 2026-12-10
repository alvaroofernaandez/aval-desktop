# aval logo masters

Extracted from `design/canvas/AppIcons.dc.html` and
`design/canvas/LogoSystem.dc.html`; `crates/app/tests/icon.rs` keeps them equal
to the boards.

| File | What it is |
| --- | --- |
| `master.svg` | The mark: ring, check and underscore, stroke `currentColor` |
| `dots.svg` | The mark drawn in dots |
| `horizontal.svg` | Mark and wordmark side by side, on paper |
| `vertical.svg` | Mark above the wordmark, on paper |

## Construction

512 canvas on a 64 grid, stroke 64 with round caps and joins, ring radius 86.

## Never

- Never put the mark inside a frame.
- Never give the mark a colour: it is ink on paper or paper on ink.
- Never add a gradient or a glass effect.
- Never thin the stroke below 64 on the 512 canvas.

## Motion

The logo animates only in onboarding and About, and not at all when
`motion.logo_animation` is false. Both land with those screens.
