# Conversation driver and screens (#39)

Next slice after the base layer (#262-#273): make the conversation usable.

## Goal

A live agent behind the window: a driver that runs `aval acp -- <agent>`,
feeds its updates to the transcript reducer and ends the child on close; then
the new-conversation screen and the transcript view.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| The transcript lives in the UI entity; a thread owns the ACP client and sends `Event`s | the reducer stays pure and single-owner | A shared `Mutex<Transcript>` |
| The driver loop is generic over an `emit` closure and a command receiver | the test reads events from a Vec, the window from a futures channel | Tying it to GPUI |
| `AcpClient::poll` tells idle from closed | an exited agent must become a notice | Guessing from `recv_timeout` |
| Dropping the command sender ends the loop, and `Agent` drop kills the child | close and quit need no extra call | An explicit kill API |

## Tasks

- [x] **PR 1 driver**: `AcpClient::poll`, `driver.rs` (Event, Command, run loop), fixture and test over the fake agent.
- [x] **PR 2 screens**: i18n, new-conversation screen, transcript items view, a `Session` entity wired to the driver (composer, permission dock, notices).
- [ ] Later: command card, shell view, edit card, helpers, plan island, markdown, fs/*, restore.

## Not in this plan

terminal/* and fs/* requests from the agent are not answered by the driver yet.
