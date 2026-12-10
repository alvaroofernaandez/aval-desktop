# Workspace gaps G2 and G3 (#4 PR 5)

Issue #4, PR 5: the two core gaps now on aval main, G2 (aval#410, PR 424:
`resize`, `run` with `cols` and `rows`) and G3 (aval#411, PR 423: `run` with
`restart`, `restoring` to `alive` is a new stream).

## Goal

A pane tells core its size in cells, so `stty size` prints it and full-screen
programs draw right; a terminal started with `restart` survives
`aval ctl restart` and its pane clears and replays from seq 0.

## Size and split

About 600 changed lines, three chained PRs (aval-work-units):

- **1 `feat/workspace-gaps-1-protocol`:** `Run` gets `restart`, `cols`,
  `rows`; new `Resize` request; fixture and type tests; a check against a real
  `aval ctl serve` that skips when the binary lacks the methods;
  `docs/core-contract.md`.
- **2 `feat/workspace-gaps-2-pane`:** `Pane` tracks the terminal state
  (`ls` at open, `model.changed` after); `restoring` to `alive` clears the
  pane and resets the stream; after a reconnect the frame reopens the views.
- **3 `feat/workspace-gaps-3-resize`:** pure `ResizeGate`; `Wired::resize`
  through the writer thread (latest size wins, one request per wake); the view
  reports its cell grid once per paint; resend after open and after
  `restoring` to `alive`; `not_running` ignored.

## Facts read before planning

- aval `docs/core-protocol.md` (main): `resize {id, cols, rows}` -> `{}`, 1 to
  65535, errors `bad_request`, `not_found`, `not_running`; `run` takes `cols`
  and `rows` both or neither, and `restart`. Core does not store the size.
- `restoring` to `alive`: discard the pane, read `terminal.output` from seq 0,
  no `terminal.resync`. The tail is replayed only to a client that attaches
  while `restoring`.
- The app starts no terminal today (`TerminalView::spawn` opens ids from the
  tree), so `run` params land in the protocol type only.
- The view computes its grid in `view.rs` `prepaint` (once per paint, so once
  per frame) and already skips an unchanged size.
- Views do not reconnect: when core stops, the reader ends. The link thread
  reconnects and sends `LinkState::Ready` again; reopening the views then gives
  a fresh replay and a fresh first size.
- aval's conformance suite covers handshake, ids and events only (no method
  cases), and CI pins `aval@v0.6.0`, which lacks both methods. No conformance
  case can be added; the real-core test skips cleanly there.
- The `state` op of `model.changed` names the pane `tN.pane` (as the exit line
  already relies on).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `Resize::new` rejects 0 and `u16` carries the upper bound | Core answers `bad_request` otherwise; the type makes it unrepresentable | Checking at the call site |
| `ResizeGate` (pure) decides what to send: last sent size, `forget()` | Debounce and resend are tested without GPUI | Logic in the paint closure |
| The writer thread merges queued sizes to the latest, one `resize` per wake | At most once per frame without a timer, like `coalesce` | A timer |
| A `not_running` from `resize` is ignored | The terminal exited; the exit line shows it | Surfacing an error |
| Reopen views when the link returns to Ready | Reuses the open path: replay from 0 and first size | Reconnect loop inside `Wired` |
| Real-core test skips unless the `aval` found has `resize` | CI pins v0.6.0 | Failing CI or no test |

## Tasks

1. RED `protocol/tests/types.rs`: `run` with restart and size serialises,
   `Resize` zero is refused; GREEN types. Fixture `resize`; real-core test.
2. RED `app/tests/terminal.rs`: `restoring` then `alive` clears the pane and a
   replayed tail shows while `restoring`; `reconnected(prev, now)`; GREEN.
3. RED `ResizeGate` tests and a `wired` test (FakeCore receives `resize`, a
   `not_running` reply does not stop the writer); GREEN.
4. Docs, manual check against a core built from aval main, checks, PRs.

## Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.

## Out of scope

- Starting terminals from the app (`tab.new`, G1); `restart` on them.
- Conformance cases (core owns that suite).
