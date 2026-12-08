# 0002. Talk to core over its unix socket

Status: accepted (2026-12-08)

## Context

[ADR 0001](0001-gpui-app-in-three-crates.md) says the desktop starts `aval`
and speaks a JSON-RPC protocol over stdio. It took that from aval
[ADR 0008](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0008-process-boundary-core-memory-desktop.md)
without reading core's code. aval core v0.6.0 does something else:

- `aval ctl serve` serves a unix socket. Each line is one JSON object, and the
  protocol version is `1`
  (`internal/core/api/protocol.go:13-18`, `docs/core-protocol.md:7-16`).
- The messages are aval's own, not JSON-RPC 2.0. They have no `jsonrpc` member,
  error codes are strings, and the first request must be `hello`
  (`docs/core-protocol.md:18-32`).
- One core runs per user. It holds a lock on `core.lock`, and every client
  connects to the same socket. Core has no stdio mode.
- The terminals live inside the core process. Core kills them all when it gets
  `SIGINT` or `SIGTERM` (`cmd/aval/ctl_serve_unix.go:34-46`).
- `aval ctl serve` runs in the foreground. Nothing in aval starts it.

Issue [#4](https://github.com/alvaroofernaandez/aval-desktop/issues/4)
requires that closing the window never stops the terminals. That only works
if core outlives the window.

An app opened from the macOS Finder gets a minimal `PATH`
(`/usr/bin:/bin:/usr/sbin:/sbin`). aval is usually installed elsewhere, such
as `~/.local/bin`. A core spawned by the app also passes its environment to
every terminal it opens.

## Decision

- **Transport.** The desktop connects to core's unix socket and speaks its
  JSON-lines protocol, version `1`. It finds the socket the way core does:
  `$XDG_RUNTIME_DIR/aval/core.sock` when that variable is an absolute path,
  otherwise `core.sock` in `${XDG_STATE_HOME:-~/.local/state}/aval/core/`.
  [docs/core-contract.md](../core-contract.md) pins every method, event and
  error.
- **Lifecycle.**
  1. Connect to the socket and send `hello` with `{"version":1}`.
  2. If there is no socket, or it refuses the connection, start core:
     - Resolve the user's environment once, as editors do: run
       `$SHELL -i -l -c` with a command that prints the environment, with a
       10 s timeout. On timeout, use the app's own environment and log a
       warning.
     - Find `aval` on that `PATH`. The `core.aval_path` setting overrides it.
     - Spawn `aval ctl serve` with that environment, in a new session
       (`setsid`). Its stdin goes to `/dev/null`, and stdout and stderr are
       appended to `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/core.log`.
       Never use a pipe: core would get `SIGPIPE` once the app quits.
  3. Poll the socket every 50 ms for up to 5 s. Then show the "aval no
     responde" state of the CoreStates board.
  4. Never stop core. Quitting the app closes its connections and nothing
     else.
- **Minimum core.** Tag `v0.6.0`, protocol `1`. A `version` error on `hello`
  shows the "aval necesita actualizarse" state of the CoreStates board.
- **Conformance.** CI runs `aval ctl conformance --protocol 1` against the
  `protocol` crate.
- **Platforms.** macOS and Linux. Windows waits for a core transport there.
- **`crates/protocol`** holds the socket path rule, starting core, the line
  framing, the requests and the event stream. It replaces the "JSON-RPC
  transport over stdio" of ADR 0001.

## Rejected alternatives

- **A stdio mode in core.** Each window would own its core, so the terminals
  would die with the window. It would also break the single core per user
  that the lock enforces.
- **A JSON-RPC 2.0 layer in aval.** It adds a layer and gains nothing. Core
  already documents its protocol and tests it with a conformance suite.
- **Core as a child of the app, in the app's session.** Quitting or crashing
  the app could take core and every terminal with it.
- **A launchd agent that keeps core running.** aval ships no service file. It
  would add an install step and an aval change, for a gain the spawn above
  already gives.

## Consequences

- ADR 0001 gets an amendment. Its "JSON-RPC transport over stdio" and "ADR
  0008 says stdio" lines no longer hold.
- aval ADR 0008 still says stdio.
  [aval#414](https://github.com/alvaroofernaandez/aval/issues/414) amends it.
- Core lacks some methods the window needs, such as PTY resize and pane
  operations.
  [docs/core-contract.md](../core-contract.md) lists each gap with its aval
  issue. A desktop issue that needs one stays `status:blocked` until it ships.
- Any process of the same user can drive the terminals, as core intends. The
  desktop adds no authentication of its own.
