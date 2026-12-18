# Command card and terminal fixes (#39)

Part of #39. Two chained PRs.

## Goal

A command the agent runs does not freeze the conversation, dies with it, and
shows as a live card the person can open in the real terminal.

## Decisions

| We decided | Because | Instead of |
|---|---|---|
| `wait_for_exit` is parked in the Host and answered when core's exit event arrives | cancel and permission answers must not queue behind a running command | A thread per wait |
| Terminals the agent leaves alive are killed when the Host drops | The conversation closing must leave no process behind | Trusting the agent to release |
| The Host reports `Started/Output/Exit` observations; the driver turns them into events | The card is a pure model in core, fed by the same stream | A second subscription |
| Elapsed time is an argument of the model; the view ticks every 100 ms while a card works | No clock in core | `Instant` in the model |
| "Abrir en la terminal" hides the conversation instead of closing it | Dropping the session ends the driver and the Host kills every unreleased terminal, including the one shown | Detaching the terminal from the Host (the agent would still die) |
| A card whose terminal was released, killed or lost with the agent ends as "Detenido" | A card never stays Working forever and the tick stops | Showing "Terminado" without an exit code |
| "Abrir en la terminal" shows only for terminals the workspace holds | A link that goes nowhere is worse than none | Always showing it |
| Seconds: two decimals under 1 s, one decimal above (board: 0,41 / 2,3 / 3,1) | Verbatim from Transcript board | Whole seconds |

## Tasks (TDD, one commit each)

PR 1 (fixes)
1. Protocol: park `wait_for_exit`, answer on exit (`Host::defer`, `Host::ready`); driver uses them; test with the fake agent that a cancel overtakes a pending wait.
2. Protocol: `Terminals`/`Host` kill unreleased terminals on close/drop; RecordingCore test.

PR 2 (card)
3. Core: `conversation::command` model (output tail, status, footer text) with i18n es/en.
4. Protocol/app: Host observations to driver events, transcript items.
5. App: card view, live tick, "Abrir en la terminal" wired to the frame.

## Not done here

Shell view inside the conversation, ANSI colours in the output, resize (aval#410).
