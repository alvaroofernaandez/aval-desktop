# hub-notes-gaps: close the visual gaps of #50

Part of #50. Board: design/canvas/HubNotes.dc.html.

## Gaps (from the board vs the app image)
1. The Insights banner clips its text and pushes Revisar out of the card (no `min_w_0`/wrap).
2. The banner says "Insights puede proponer lecciones"; the board says "2 lecciones propuestas" once Insights proposed some.
3. Lesson sizes show `412/1200`; the board and the issue want es-ES grouping `412/1.200`.
4. No "Lección nueva" draft card (borrador, size meter, trigger chips, validation alerts).

## Tasks
- [ ] T1 core: `Draft` validation (too long, matches any command) + `lesson_add_args`, tests first.
- [ ] T2 app: banner fix, count title, grouped numbers.
- [ ] T3 app: draft card with name/command/body fields, saved with `aval lesson add` (CLI is the truth), list re-read on exit 0.
- [ ] T4 i18n es/en, harness fixture, tighten visual limits only.

## Not possible (no core method)
- Draft preview from core: there is no read of drafts; the card is client-side authoring only.
