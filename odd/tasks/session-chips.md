# Session chips and context ring (#42)

The chips above the message box (helpers, processes, changes, tasks) and the
context ring with its card.

## Goal

A person sees what the conversation is doing without opening another panel: a
chip only when it has something, one card open at a time, and a ring that warns
before the context is full.

## Facts read before planning

- `Transcript` already holds the sources: `helpers()`, `plan`, `usage`, the edit
  cards and the `Command` items. Nothing counts them for a chip.
- `chips::usage` drew the context as text only, before T4a.
- `relay.status` is a core method now (`RelayStatus`, read by the hub), so
  `aval relay status --json` and its parser are not needed.
- `usage_update` carries `used` and `size`, no breakdown by kind
  (aval `docs/acp-conversation.md`, still a hypothesis: aval#471).
- `review.diff` reads a folder: it cannot tell this conversation's changes from
  older ones, nor find a helper's own copy. The edit steps carry both the diff
  and the helper (`parent`).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Cambios comes from the edit steps, kept as of the last turn end | the card says "en esta conversación" and groups by helper | `review.diff`, as the issue proposed |
| A process is a command still working when its turn ended | the issue: "left running in the background" | Every command the agent ran |
| Relay on and off comes from `relay.status` | it exists in core and the hub reads it | Parsing the CLI's JSON |
| Without a breakdown the ring card shows the total only | the issue allows it; nothing is invented | Estimated sizes by kind |
| "Hacer sitio automáticamente" is not drawn | no source and no writer in ACP | A switch that does nothing |

Limits: a change made by a shell command has no edit step, so Cambios misses it;
two edits of the same lines count twice, as the turn footer does.

## Tasks (one PR each, under 400 lines)

- [x] **T1** core `conversation/chips.rs`: counts, changes by owner, processes, ring level.
  RED first: `conversation_chips::chip_hidden_when_empty`.
- [x] **T2** the chip row over the box, `conversation.chips.*` in es and en; Tareas opens the plan panel.
  RED first: a view test that a chip appears with its first item.
- [x] **T3** the cards, one at a time; Esc or a second click closes. Three PRs, to stay under the size limit:
  - [x] **T3a** the card itself and Procesos: a process opens its terminal, a failed one is red until its card opens.
  - [x] **T3b** Cambios: a file opens Review on it.
  - [x] **T3c** Ayudantes: the list of helpers. Opening a helper's activity waits for its view (#39).
- [ ] **T4** the ring and its card. Two PRs, to stay under the size limit:
  - [x] **T4a** the ring: amber from 50 %, red from 60 %, only while relay is on for the folder. Relay is read
    when the conversation opens and each time it moves.
  - [x] **T4b** its card: total, "Hacer sitio" only if the agent lists its compact command, relay state and
    thresholds. "Seguir en una conversación nueva" only if relay can be started from here.
- [ ] **T5** visual cases for the other SessionChips scenes, dark and light (the row came with T2).

## Out of scope

- The breakdown by kind, until an agent reports it (aval#471).
- Writing aval's relay or compaction settings; the hub relay screen (#49).
