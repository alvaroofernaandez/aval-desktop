# Agents list, notices and sounds (#5)

Issue #5: the right-side "Agentes" list. Boards `Agents`, `Led`, `Settings`
(Avisos). Core side: G4 (`kind`, `msg`, `tool` on blocked states) and G6
(`terminal.exit`) are on aval main (`docs/core-protocol.md`, read from
`origin/main`, 2026-12-10).

## Goal

The user sees every agent grouped by state, the list follows core events with
no polling, and the user can focus, stop and hear about agents.

## Size and split

Chained PRs, each under about 400 changed lines (aval-work-units):

- **1 `feat/agents-01-protocol`:** `kind`, `msg`, `tool` on `AgentInfo` and the
  `agent.state` event; `terminal.exit` event; fixtures and type tests; the plan
  and the deck.
- **2 `feat/agents-02-model`:** pure `core::agents`: roster from the `agents`
  result, `agent.state` and `terminal.exit` applied, grouping and order, age
  and spend text, stop flow, notify gate; catalog keys; `crates/core/tests/agents.rs`.
- **3 `feat/agents-03-link`:** the link thread keeps the roster and sends it
  as an update; a test counts requests (no `agents` poll after an event).
- **4 `feat/agents-04-panel`:** the right panel (`features/agents/`): tab bar,
  groups, rows, LED, stop confirm and result; enter and click call `focus`,
  confirm calls `kill`; visual cases against `Agents`.
- **5 `feat/agents-05-notices`:** window focus reported to core, so core
  notifies and plays sounds only while the window is in the background; Avisos
  section with the sound switch (disabled before G11).

## Facts read before planning

- `agents` and `agent.state` carry `kind` (`permission`, `question`, `auth`),
  `msg` and `tool` only for a blocked state; the next state clears them.
- `terminal.exit {terminal, exit_code}` comes after the last output and is not
  sent when core shuts down to restart the terminal.
- Core itself raises the OS notification and plays the sound, and stays quiet
  while a client reported `focus` with `focused: true`. The desktop therefore
  sends `focus` and adds no notification crate (none is in the workspace).
- No `notify.get` / `notify.set` exists in core (G11, aval#417): the sound
  switch stays disabled and shows the file's value.
- `agents` has no model or effort: rows show spend and age only (hypothesis in
  the issue stays).
- A terminal row name is the program or title of the pane (`program` in the
  frame); this PR uses the terminal id when no title is known.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Roster is pure, in `core::agents`, time passed in | Tested without GPUI, like decisions | Logic inside the view |
| The link thread owns the roster and sends copies | Same shape as the tree; no poll | Polling `agents` |
| `terminal.exit` removes the row, `error` keeps "Falló con código N" until exit | Code comes from the event | Reading `model.changed` |
| No OS notification code in the app | Core already notifies and honours `focus` | A new crate |
| Sound switch disabled before G11 | Core reads `notify.toml` once | Editing the file |
| Visual limit measured per case, written in `docs/build.md` | Text edges differ between Chrome and Metal | One 1.5% limit |

## Steps

1. Per PR: RED test on an assertion, GREEN, refactor, `scripts/check-docs.sh`.
2. PR 4 and 5 add visual cases and the manual check against an isolated core.

## Result

- PR 5 reports the window focus to core: `FocusGate` (core, pure) sends only
  changes, `FocusReporter` keeps one connection for the window's life because
  core ties the hold to the connection, and a reconnect sends the focus again.
- The sound switch stays disabled (no `notify.set` before G11). The panel
  footer shows "Sonidos apagados/activados" from `[sound] enabled` of
  `notify.toml`, read each time the panel opens (`sounds_on`, pure).
- OS notifications and sounds are core's: no notification crate was added.
- Not done: the settings switch cannot change the file; the event-to-repaint
  p95 under 50 ms was not measured; tabs core does not build yet.
