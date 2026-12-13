# Usability pass (live run 2026-12-13)

A live run of main f182b25 showed the first-run path is not usable: the intro
draws two layouts on top of each other, the theme cards are empty, step 3 has
no scroll, and the workspace opens on core's "Segundo plano" space full of
leftover bench terminals. Fix the path install -> pick project -> work. No new
features.

## Goal

From a fresh state the person sees one clean intro, theme cards with a preview,
a scrollable project list with intact radios, and lands in the space of the
project they picked, with exited terminals out of the way and tab titles that
never overlap.

## Facts read before planning

- `features/onboarding/view.rs:326` `intro()` stacks the legacy centred column
  (dots, badge, headline, buttons) over the #169 absolute 64x41 grid of 20 px
  pinned to the window's top-left; the typed name is clipped ("aval de").
- `design/canvas/Onboarding.dc.html` and `OnboardingStory.dc.html` are the
  source of truth: one scene, the mark gathers, the tagline appears below, the
  mark slides left as the setup panel rises.
- `view.rs:519` theme cards are a bg plus a label; the design draws a window
  preview in each theme and a check on the chosen one.
- `view.rs:600` the project list has no max height or scroll; the radio has no
  `flex_none`, so long paths squash it to a line.
- `frame/onboarding.rs:282` `open_first_space` creates the space; the window
  stays on "Segundo plano" afterwards.
- Core keeps exited bench terminals (known since 2026-12-11); the sidebar and
  the tab strip draw all of them; tab titles do not truncate.
- Onboarding visual cases are skipped, so the gates never saw any of this.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Follow the design files for intro and theme cards | brand rule, one source of truth | Inventing a layout |
| Hide exited terminals from sidebar and tabs | they are noise; core cannot remove them | Deleting them from core |
| Focus the new space after onboarding opens it | the person picked it | Leaving the first space selected |
| Visual cases for each onboarding screen | the gap that let this ship | Unit tests only |
| Two parallel worktrees, merged on green gates | speed, disjoint files | One long branch |

## Tasks

1. PR `fix/onboarding-layout` (worktree A): RED visual cases for intro at rest,
   theme step and space step with 12 long paths; then one intro scene per the
   design, theme previews plus check, scrollable list with `flex_none` radios.
2. PR `fix/workspace-usable` (worktree B): RED tests that exited terminals are
   not listed, that the onboarding-opened space becomes active, and that a long
   tab title is truncated; then the fixes.
3. Lead: integrate both on main, run fmt, clippy, tests, visual, docs; merge;
   run the app and check the path by eye.

## Risks

- Core may not report exited state for all terminals; then filter by what the
  model exposes and note the gap.
- Visual cases can only check composition, not the animation timing.
