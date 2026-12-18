# Hub: Memoria reads memory.status (#20)

Core aval#492: `memory.status` (no params) -> `{backend: bool, store?: "sqlite"|"engram"}`;
`store` is absent when `backend` is false.

## Goal

Opening Memoria asks core whether a memory store exists. With none, the page says "No hay
memoria configurada." instead of searching; with one, the header names it as the board does.

## Facts read before planning

- The Memory board's header reads "Memoria" and "Engram · todos los proyectos": the store
  name sits in the page description, before "todos los proyectos". The hub page keeps its own
  title; the description becomes "{store} · todos los proyectos".
- An older core answers `bad_request: unknown method "memory.status"` and lacks it in
  `hello.methods`: the page behaves as before (it searches; a core without `memory.search`
  still says "No hay memoria configurada.").
- A failed status read is not an error of the page: it falls back the same way.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Backend { Unknown, Missing, Store(name) }` in the page state | three behaviours, one value | an `Option<Option<..>>` |
| Read on every open of the page | the store can be wired while the app runs | reading once at start |
| Missing backend: no search, the message in the results area | the criterion of #20 | a search that returns nothing |
| Any failure of the status read means `Unknown` | today's behaviour is the safe one | a new error state |

## Tasks

- [x] **T1** RED protocol decodes `memory.status` with and without `store`; GREEN types and fixtures.
- [x] **T2** RED host cases: missing backend asks no search; store shows in the header; old core and failed read keep searching; GREEN.
