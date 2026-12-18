# Hub: Decks slide preview (#12)

The Decks board's large slide preview and thumbnail strip, fed by core's `decks.get`.
Part of #12.

## Goal

Picking a plan with a built deck shows its current slide large, a strip of thumbnails to pick
another, and, when the spec is invalid, core's message with a pointer to the Revisar tab. An
older core (no `decks.get`) keeps today's page. The client never reads `*.deck.json`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `DecksGet` + `DeckSlides` in `protocol/types.rs`, fake-core fixture test | same as every hub request | ad hoc JSON |
| `hub_decks::Preview` (slides or invalid message) and `thumb_shape` are pure | testable without a window | logic in the view |
| `DeckReads.slides(name)` injected; `Load<Preview>` keyed by deck name | late answers of another plan are dropped | one shared slot |
| `bad_request` becomes `Preview::Invalid(message)`; other errors keep today's page | the message is core's, the pointer is ours | showing every error |

## Tasks

- [x] **T1** RED protocol fixture test decodes slides, empty fields and `bad_request`; GREEN types.
- [x] **T2** RED `thumb_shape` and slide position; GREEN in `hub_decks.rs`.
- [x] **T3** RED host cases: preview on pick, thumbnail picks a slide, invalid shows message and Revisar link, old core unchanged; GREEN view, reads, i18n.
- [x] **T4** Visual: Decks board shot, limits only tighten.
