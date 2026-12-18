# Checklist panel (#11, view B)

The agent's `checklist` panel (`ui.shown` kind `checklist`) has a tested model
in `crates/core/src/checklist.rs` and its calls in
`crates/app/src/features/checklist/link.rs`, but nothing reaches the window:
the link thread drops `ui.shown`, never reads `ui.ls`, and no view draws a
panel. Wire it end to end. No new core method.

## Goal

When an agent shows a checklist, the window draws it beside the panes
(Panels board, card "Lista de pasos"): title "Reintentos: 2 de 5 hechos",
rows with a box, "marca lo que esté hecho", "Omitir" and "Enviar respuesta ⏎".
The person ticks rows and sends `{ticked: [ids]}` through `ui.answer`; a new
revision from the agent replaces the rows live; the stale lines show.

## Facts read before planning

- `workspace/link.rs::follow_with` reads `session.events` and only handles
  agent and model events; `Update` has `Link`, `Tree`, `Agents`.
- `workspace/window.rs::follow` folds every update into a cloned `Workspace`;
  a panel the person edits cannot live there (each update would overwrite it).
- `checklist::Panels::{show, listed}` take `now` in seconds; `Panel::tick`
  closes a panel after 300 s.
- `ui.shown` is not replayed: `ui.ls` after each connect fills what was missed.
- The plan view (`frame/plan.rs`) is the pattern for a panel beside the panes.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Update::Panel { ui, answered }` handed straight to the frame | the frame owns the draft | Storing panels in `Workspace` |
| `ui.ls` on `session.requests` after connect, in `follow_with` | one connection already open | A second connection per list |
| "Omitir" hides the panel in this window only, sends nothing | the contract has no skip answer (hypothesis, noted in the PR) | Sending an empty `ticked` |
| The answer runs on the background executor through an injected fn | UI never waits on core; tests fake it | Calling the socket from render |

## Tasks

- [ ] **T1** link: `ui.shown` and `ui.ls` reach the UI as `Update::Panel`.
  - RED: `crates/app/tests/agents.rs` fake core sends `ui.shown` kind
    `checklist`; `follow_with` hands it on; `ui.ls` entries come first with
    `answered`.
- [ ] **T2** frame: the checklist slot and its view beside the panes.
  - RED: host case `cases/checklist.rs`: a panel shows its title; clicking a
    row ticks it; "Enviar respuesta" calls the answerer with the ticked ids and
    the panel reads answered; an answer `Stale` shows the changed line;
    "Omitir" hides it; a newer revision replaces the rows.
- [ ] **T3** docs: issue #11 status comment; criteria met for view B.

## Out of scope

- The "Tareas N/M" chip (session chips are #42, blocked by #39).
- Binding a checklist to an `odd/tasks` file (no payload field names a file).
