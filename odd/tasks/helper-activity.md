# A helper's activity (#39, unblocks #42)

What a helper was asked, its steps and how it ended, in a panel beside the
conversation.

## Goal

A person picks a helper in the card of its chip, with the mouse or with ↑ ↓ and
Enter, and reads its activity without leaving the conversation.

## Facts read before planning

- Board: `Subagents`, scene `activity` (the panel on the right, 260 px wide at
  (1014, 42)): name, "Trabajando · 6 pasos · 1 min 7 s", then Encargo, Pasos,
  Resultado and Detalles.
- Core has the states, the steps (`Step.call.parent`) and their times.
- `wire::update` drops the prompt and the text result of a tool call: `ToolCall`
  and `ToolPatch` keep only title, kind, state, diff and parent.
- The `Helper` rows of `chip_cards::helpers` open nothing today, and no key moves
  through them (`Session::key` only handles Esc for a card).
- `stop_helper` changes the view only; nothing in ACP stops one helper
  (aval `docs/acp-conversation.md`).
- The nesting field and the prompt's place in `rawInput` are hypotheses until an
  authenticated capture exists (aval#471).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| The session draws the panel, on its right | the transcript lives there and the panel is a view of it | A slot of the frame, as the plan has |
| Prompt and result are read in `wire.rs` only | a capture that disagrees is one edit | Reading JSON in the view |
| "Detener" is not drawn | it would say "Detenido" while the helper goes on | A button that only changes the view |
| Model, effort and tokens are not drawn | no source reports them per helper; the issue allows it | Estimates |
| Missing prompt or result hides its section | nothing is invented | An empty heading |

## Tasks (one PR each, under 400 lines)

- [x] **T1** core: `ToolCall` keeps the prompt and the text result; `Transcript::activity(id)` gives
  the helper, its prompt, its steps in order, its time and its result.
  RED first: `conversation_helpers::the_activity_has_what_it_was_asked_and_its_steps`.
- [x] **T2** view: the panel; a click on a helper opens it, "Volver a los ayudantes" goes back, Esc closes it.
  RED first: a view test that a click on a row opens that helper's activity.
- [ ] **T3** keys: ↑ ↓ choose in the helpers card, Enter opens; the chosen row is marked and announced.
  RED first: a view test that ↓ then Enter opens the second helper.
- [ ] **T4** visual: the panel against `activity`, dark and light, and a case that must fail.

## Out of scope

- Helper cards and results inside the transcript, the sidebar list and the quit warning (#39).
- Stopping a helper, until the agent can be asked to.
