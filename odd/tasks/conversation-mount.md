# Conversation mount and agent requests (#39)

Part of #39. `Session` and the driver exist (#320-#322) but nothing mounts them,
and the driver ignores `terminal/*` and `fs/*` requests of the agent.

## Goal

A person opens a conversation from the palette or a chord, talks to the agent,
and the agent can run commands and read or write files inside the folder.

## Decisions

| We decided | Because | Instead of |
|---|---|---|
| `conversation.open` action, mounted over the pane area like the kanban | Same pattern, same focus handling | A new overlay type |
| Closing drops the `Session`, which drops the sender and ends `aval acp` | The driver already ends on a dropped sender | An explicit kill call |
| A `Host` (terminals + fs) in the protocol crate, generic over `CoreTerminals` | Testable with the fake agent and `RecordingCore`, no GPUI | Logic inside the driver |
| `SocketTerminals` over core's `run`, `wait`, `kill` and a per-terminal `subscribe` | The terminal is the same one the person can open | A private pty |
| fs confined to the session cwd (symlinks resolved, `..` refused) | The agent must not touch files outside the folder | Trusting the path |
| Unknown agent requests get JSON-RPC -32601 | The agent must not hang waiting | Ignoring them |

## Tasks (TDD, one commit each)

1. Protocol: `respond_error`, `Terminals::exited`, `acp::files` (confined read/write).
2. Protocol: `Host` (terminal/* + fs/*), `SocketTerminals`; driver answers requests.
3. App: `conversation.open` action, i18n es/en, frame mount, close on Esc, window test.
4. Command card (only if time allows).

## Not done here

Live command card, "Abrir en la terminal", killing leftover terminals when the
conversation closes.
