# Hub: Memoria page (#20)

The page `hub.open_memory`: search what agents learned in earlier sessions through core's
`memory.search`, read-only. The board (`Memory.dc.html`) draws a 260 px right sidebar; the
hub nav has "Memoria" too, so one view (the hub page) serves both. Reported in the PR.

## Goal

A person types in "Buscar en la memoria", narrows with the type chips, reads the newest
entries first, opens one, and copies its content. Never an Engram client.

## Facts read before planning

- aval main: `memory.search {query, project?, type?, limit?}` -> `[{id, project, type,
  scope, title, content, topic_key?, created_at?}]`, newest first. `created_at` is RFC 3339
  and absent when the store does not know it. `query` must not be blank (`bad_request`),
  `limit` 1..100 (default 20). Hits past the 1 MiB line are dropped, oldest first.
- A core with no memory backend answers `[]`: the same as a store with no match. The page
  cannot tell them apart; "No hay memoria configurada." is shown only for a core that does
  not serve the method (older core), and an empty result says "Sin resultados para «X».".
- The result has no store name, so the header reads "Memoria" and "todos los proyectos".
- "Abrir en panel" stays hidden until spike #3 / ADR 0003 settles the memory pane kind.
- Blank query: core refuses it, so the page sends nothing and shows a hint.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `hub_memory.rs` holds the chip-to-type map, the sub-line, the date and the count | pure, tested without a window | logic in the view |
| Reads in their own `MemoryReads` (search + copy) | like `DeckReads`; tests never touch a socket or the clipboard | a field on `Reads` |
| Search runs after a 250 ms pause in typing, and at once on a chip | the debounce is the builder's choice, not a setting | a search per key |
| A stale answer (older query) is dropped | typing fast must not show old results | last-writer-wins |
| Typing goes through the sheet's key handler | the hub has one focus handle; `settings::field::line` draws the caret | a second text-input widget |
| Sorted as core returns | core already answers newest first | sorting again |

## Tasks

PR 1 `feat/hub-memory-01`: protocol type and `hub_memory.rs`.

- [x] **T1** RED `hub_memory::tests::chip_maps_to_core_type`; GREEN `Chip`.
- [x] **T2** RED sub-line `<type> · <project> · <date>` with the date only when present; GREEN.
- [x] **T3** RED protocol decodes a `memory.search` sample and an empty result; GREEN `MemorySearch`.

PR 2 `feat/hub-memory-02`: reads, the page, states, Copiar.

- [ ] **T4** RED host case: typing and a chip search through the read with the mapped `type`; GREEN.
- [ ] **T5** RED empty, no-backend (method absent), error with Reintentar; GREEN.
- [ ] **T6** RED Copiar puts the content of the open result on the clipboard; GREEN.

## Not built

"Abrir en panel" (waits for ADR 0003), the store name in the header, saving or editing.
