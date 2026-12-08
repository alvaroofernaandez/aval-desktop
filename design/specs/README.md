# Board specs

Build briefs written while the canvas was made (2026-12-08). They keep what a
board cannot show on its own: intent, timers, scenes, pixel rules and which aval
data feeds each screen.

Where a brief and a board differ, **the board wins**. For example, the briefs
say "Copy in English", but the owner later asked for the whole design in
Spanish: see [the copy rules](../copy.md). Paths under `scratch/` point to the
working files kept in the local archive `.agents/design-archive/`, which is not
in git.

| Brief | Covers |
| --- | --- |
| [SPEC.md](SPEC.md) | The agent conversation: window, transcript items, composer, LED, motion, brand marks. |
| [SPEC-core.md](SPEC-core.md) | Decisions and aval core screens: window modal, docked decision card, hub frame, aval strings to reuse. |
| [SPEC-more.md](SPEC-more.md) | Water reminder, helpers, conversation chips, attachments, history, app lifecycle, skills hub. |
| [SPEC-preview.md](SPEC-preview.md) | Image previews and visual design proposals. |
| [AUDIT-v06.md](AUDIT-v06.md) | The canvas checked against aval v0.5.0..`a00eea46`: what each board shows and which aval call it comes from. |
