# Hub: Relay handoff-note switch and header (#49)

Core aval#493: `relay.note.set {on}` -> `{note: "on"|"off"}`; `relay.status` gains `note`.

## Goal

The "Nota de traspaso" switch shows `relay.status.note` and flips it through core. In
Estado the badge and "Pausar" sit in one row and Pausar is a switch, as HubRelay draws it.

## Facts read before planning

- A core without the method answers `bad_request: unknown method "relay.note.set"`; its
  `hello` also lacks the method in `methods`.
- A core without `note` in the status: the switch reads as off and is disabled.
- The board draws the note switch on (fg fill), the Pausar switch off (strong border).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| The note write is a core call, injected as `Reads.relay_note` | no CLI subcommand exists; tests never touch a socket | the runner |
| Support is `note: Option<bool>` in the model; none disables the switch | an older core never sends the key | probing `hello` twice |
| After a write, `read_relay` again | same as the other hub writes | patching local state |
| Pausar becomes a switch in the header row | the board | a button under the badge |

## Tasks

- [ ] **T1** RED protocol decodes `note` and `relay.note.set`; GREEN types and fixture.
- [ ] **T2** RED host cases: toggle calls the write with the flipped value and re-reads; old core disables the switch; GREEN.
- [ ] **T3** Header row and visual limits; i18n es/en.
