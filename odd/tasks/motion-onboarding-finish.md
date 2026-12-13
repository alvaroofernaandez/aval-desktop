# Finish #25 (motion) and #24 (onboarding)

PRs #151-#154 built most of both issues. This plan audits every acceptance
criterion against the code, then builds what is missing, in three PRs under
about 400 changed lines each.

## Goal

Both issues can be closed: the terminal cursor really blinks, the Motion and
Onboarding boards have visual cases, the idle bench has a "before" figure, the
intro draws the logo and types the name, "Repetir" replays it, and the copy and
the `aval version` reader are checked against the real thing.

## Facts read before planning

- `Prefs::caret_blinks()` exists (`theme/motion.rs`); the terminal view paints a
  solid cursor quad in `terminal/view.rs` and never asks the clock.
- `aval version` on this machine prints `aval dev (darwin/arm64)` plus
  `commit:`, `built:`, `channel:` lines, byte for byte the saved dev sample.
  aval's source (`cmd/aval/version.go`) prints a release as
  `aval 0.6.1 (darwin/arm64)`, with no `v`, and a pre-release as
  `aval 0.7.0-rc.1`. The saved release sample says `v0.6.1`: invented. A
  `0.6.0-rc.1` would read as 0.6.0 and pass the "at least v0.6.0" rule.
- The failing-row lines (`No encontramos aval en tu equipo.`, ...) are in no
  board and not in `design/copy.md` (they are the undrawn D12 state). The
  canonical lines that do exist: CoreStates `aval necesita actualizarse`
  (used), `copy.md` "No se puede conectar con aval" (we say "aval no
  responde."), and the Onboarding board's version value `aval 0.12.0` (we show
  `v0.12.0`) and its link-line `Comprobando aval…` / `Buscando aval…` (not shown).
- The board's `Repetir` lives in the "Todo listo" toast of the tour; the tour
  clicks through setup by itself, changing the theme and opening a space.
- `design/out/` is made by `node design/tools/shoot.mjs <Board>`; CI shoots a
  list of boards in `.github/workflows/rust.yml`; `docs/build.md` has the same list.
- The idle scenario exists with one run at 7f5e83b and no run from before the
  motion work (parent of #151 is 746bea9).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Blink is a pure `caret_on(t_ms)` over the `caret` token; the terminal samples the clock only while focused, blinking enabled and the cursor shown | idle CPU stays at zero for an unfocused or still terminal | A timer in the view |
| The failing-row lines stay, one changes ("aval no responde." becomes the copy.md line) and the rest are recorded as undrawn in `docs/build.md` | no board or copy.md defines them; inventing a "check" would be false | Claiming they were verified |
| Version value reads `aval 0.12.0` and the `Comprobando aval…` line is shown | the board says so | `v0.12.0` |
| A pre-release of the minimum (`0.6.0-rc.1`) is too old | semver orders it below 0.6.0 | First-semver-only |
| Intro is a pure timeline (`intro_frame(t_ms)`) of the board's phases and 24 mark dots; the view paints it from the shared clock | testable without a window; reduce skips it | Per-dot GPUI animations |
| The self-playing tour (ghost pointer) is not built | it would write the person's theme and open a real space unasked | Reproducing the prototype's autoplay |
| "Repetir" replays the intro | the board's control for it | A new setting |
| "Before" idle figure measured on 746bea9 with the same still window | the only way to get the number | Leaving the criterion unmeasured |

## Tasks

PR 1, `feat/motion-finish`
1. RED `tests/motion.rs::caret_steps_on_then_off_over_one_second`; GREEN
   `motion::caret_on`.
2. RED a terminal view test: a focused terminal with blinking on holds the
   clock while it shows a cursor, a still one does not; GREEN the view.
3. Visual cases for the Motion board (LED state cards), `rust.yml` and
   `docs/build.md` lists. Record the baseline idle run in `docs/bench.md`.

PR 2, `feat/onboarding-finish-checks`
4. RED protocol sample test for the real release line and the pre-release;
   RED `version_check_rejects_a_prerelease_of_the_minimum`; GREEN reader fix.
5. RED copy tests (value `aval 0.12.0`, unreachable line); GREEN i18n and view;
   show `Comprobando aval…`.
6. Visual cases for Onboarding scenes `core`, `theme`, `space`.

PR 3, `feat/onboarding-finish-intro`
7. RED `intro_frame` tests (phases, typed letters, mark dots land on the grid,
   reduce yields the final frame); GREEN core module and view painting.
8. "Repetir" control on the intro, with its i18n string and a view test.

## Safety

No core call beyond the existing `hello`. The baseline run uses a scratch
worktree outside the repo. Nothing is installed or updated.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`.
