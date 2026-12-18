# Hub: Decks Crear builds through decks.build (#12)

The Crear tab calls core's `decks.build` and draws the five steps of `deck.progress`.
Part of #12.

## Goal

Crear shows validate, render, layout, print and done greyed, marks each as its event arrives,
shows the PDF path and rereads the page on done. A spec that fails gives the Revisar-style list
with "Ir a la N"; other errors show core's message. An older core (no `decks.build`) keeps the
`aval deck build` runner button.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Errors gain an optional `data` (raw JSON) in `protocol` | core adds it additively; old decoding is untouched | a new error type |
| The build runs on its own connection, progress on a second subscribed one | `decks.build` holds its connection until the end; events go to subscribers | the shared read connection |
| `hub_decks::Build` (steps, pdf, problems, message) is pure, keyed by deck name | late events of another deck are dropped | state in the view |
| Unknown method keeps the runner card | older cores stay usable | an error |

## Tasks

- [x] **T1** RED protocol fixtures: success with events, problems in `data`, unknown method; GREEN `DecksBuild`, `Event::DeckProgress`, `CoreError.data`.
- [x] **T2** RED pure `Build` state (steps mark in order, other deck ignored); GREEN in `hub_decks.rs`.
- [x] **T3** RED host cases: steps grey then marked, done rereads, problems with Ir a la N, error message, old core keeps runner; GREEN view, reads, i18n.
- [x] **T4** Visual: Decks Crear shot, limits only tighten.
