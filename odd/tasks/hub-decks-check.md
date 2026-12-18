# Hub: Decks Revisar list and early preview (#12)

Revisar lists the problems core's `decks.check` finds, each with "Ir a la N"; the preview asks
`decks.get` whenever the plan has a spec. Part of #12.

## Goal

The Revisar tab shows every problem of the deck at once (slide 1-based, 0 = whole deck), a
valid state for `[]`, and for a problem on a slide a button that switches to the Deck tab and
selects that slide. An older core (no `decks.check`) keeps the `aval deck check` runner button.
The preview no longer waits for a PDF.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `DecksCheck` + `DeckProblem` in `protocol/types.rs`, fake-core fixture test | same as every hub request | ad hoc JSON |
| `DeckReads.check(name)` returns `Option<Vec<Problem>>`, none on an older core | the runner card stays as the fallback | hiding Revisar |
| `Load<Vec<Problem>>` keyed by deck name, read when Revisar opens | late answers of another plan are dropped | one shared slot |
| `decks.get` is asked for any plan with a spec; the Deck tab shows the preview above the "no PDF" card | `decks.get` works from the spec alone | waiting for a build |
| The board's per-problem JSON path is not drawn | `decks.check` sends only slide and text | inventing a path |

## Tasks

- [x] **T1** RED protocol fixture test decodes problems, empty list, `not_found`; GREEN types.
- [x] **T2** RED host cases: any plan with a spec asks `decks.get`; GREEN.
- [x] **T3** RED host cases: Revisar reads the problems, "Ir a la N" selects slide N on Deck, `[]` is valid, old core keeps the runner; GREEN view, reads, i18n.
- [x] **T4** Visual: Decks Revisar shot, limits only tighten.
