# Hub: Decks gaps (#12)

Closes what the Decks board draws and core already supports. Part of #12.

## Goal

The page reads "Planes y decks" and has the board's three tabs (Deck, Revisar, Crear), each
reusing the existing runner jobs. No webview, no new core method.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Page::title_key`: the title differs from the nav label only for Decks | the board's nav says "Decks", its h1 "Planes y decks" | renaming the nav row |
| Tabs `Deck`, `Revisar`, `Crear` in `Decks.view`; Revisar and Crear show the command line and one button that runs the existing job | the CLI gives no JSON or per-step events | inventing an error list or steps |
| `hub_decks::command_line` builds the shown `aval deck ...` text from the same arg builders | one source for what runs and what is shown | a second string format |

## Tasks

- [x] **T1** RED `Page::Decks.title_key()` is `hub.page.decks.title`, the rest follow `label_key`; GREEN.
- [x] **T2** RED `command_line(build_args(..))`; GREEN.
- [x] **T3** RED host case: picking a tab shows it and a new plan keeps it; GREEN tabs and views.

## Not built (needs a core method that does not exist)

- Slide preview and thumbnails: the board draws them from the spec's slides; core serves no
  method that returns a spec's content (`decks.ls` lists names and paths only), and reading
  `*.deck.json` from disk is the client-side reader the issue forbids.
- Revisar error list with "Ir a la N": `aval deck check` has no JSON.
- Crear build-steps list and Resultado toggle: the CLI emits no per-step events.
