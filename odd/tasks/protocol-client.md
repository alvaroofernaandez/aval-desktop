# Plan: core client over the unix socket (#31)

Status: in progress. Three chained PRs, as issue #31 splits them:

| PR | Branch | Base | Holds |
| --- | --- | --- | --- |
| 1 | `feat/protocol-wire` | `main` | Plan, dependency rows, socket path, framing, types, events, errors, fake core, fixtures. |
| 2 | `feat/protocol-client` | PR 1 | The three connection kinds, the 22 calls, start recipe, reconnect state machine, startup recipe. |
| 3 | `ci/protocol-conformance` | PR 2 | `examples/conformance.rs` and the CI job `conformance`. |

## Goal

Build the whole client of [docs/core-contract.md](../../docs/core-contract.md)
in `crates/protocol`, so the app speaks to core through one typed API and the
conformance suite of aval v0.6.0 passes in CI.

## Inputs

- Issue #31 (scope, acceptance criteria, files).
- [ADR 0002](../../docs/adr/0002-core-over-its-unix-socket.md): transport and
  lifecycle.
- [docs/core-contract.md](../../docs/core-contract.md) sections 2 to 10 and 13.
- [docs/build.md](../../docs/build.md): layout, fixture format, tests, CI,
  dependencies.
- `spike/src/client.rs`: the throwaway socket client of spike #3. Read for
  what worked, not copied.

## Decisions

- **Fixture binding is `"@name"`.** The issue writes `"$name"`; docs/build.md
  and the conformance runner (contract section 13) use `@`. build.md wins.
- **I/O model.** Blocking std I/O, one OS thread per connection, `mpsc`
  channels, no async runtime, no error crate (issue #31).
- **Time is injected.** Backoff and polling take a clock and a sleeper passed
  in, so tests never sleep (build.md, Tests).
- **Errors are codes.** The crate returns the code string as an enum with an
  `Unknown(String)` arm that maps to `internal`; the UI owns the copy (#32).

## Tasks (one commit each, RED before GREEN)

### PR 1: wire

1. **Plan and deck.** This file and `docs/decks/protocol-client.pdf`.
2. **Dependencies.** Add `serde` (derive), `serde_json` and `base64` to
   `[workspace.dependencies]` and to `protocol`; `tempfile` as its
   dev-dependency. Add the `base64` (0.23.1) and `libc` (0.2.x, used in PR 2)
   rows to docs/build.md.
3. **Socket path** (`path.rs`). RED: a test per rule of contract section 2
   (absolute `XDG_RUNTIME_DIR`, relative one ignored, `XDG_STATE_HOME`,
   `~/.local/state` fallback). The function takes the environment as a lookup,
   never reads the process.
4. **Framing** (`framing.rs`). RED first: read a base64 `terminal.output` line
   from a fixture and get its bytes. Then: a response line over 1 MiB is read
   whole; a request over 1 MiB (`MaxLine`) is refused before any byte is
   written.
5. **Types, events, errors** (`types.rs`, `events.rs`, `errors.rs`). A typed
   request and result for each of the 22 methods, the 6 events, the 14 error
   codes plus unknown. Tests decode the observed shapes of the contract
   (`exit_code` always present, `review.ls` `null` as empty, `seq` omitted
   when `0`, base64 fields).
6. **Fake core** (`fake.rs`). Public. Serves one fixture on a socket in a
   directory the caller passes. Checks `recv` fields (extra fields pass),
   binds `@name`, plays `send` and `close`. RED: a fixture whose `recv` does
   not match fails the fake with the line number.

### PR 2: client

7. **Requests connection** (`client.rs`). `hello` first, ids from 1, the
   short calls, error with id `0` as the error of the current call. One
   fixture test per method and per error code; after each error the
   connection still answers.
8. **Subscribed and waiting connections.** `subscribe` with `replay:true`
   once; events to an `mpsc` channel from a reader thread; `wait` and
   `ui.wait` each on their own connection, cancelled by closing it.
9. **Seq contract and resync.** Fixture tests for continuous `seq`, the
   resync reset and a `terminal.gap` treated as resync (contract section 9).
10. **Start recipe** (`spawn.rs`). Login-shell environment with a 10 s
    timeout, `aval` lookup (`core.aval_path` wins), `aval ctl serve` with
    `setsid`, stdin `/dev/null`, stdout and stderr appended to
    `desktop/core.log`. Test with a fake `aval` script: core starts detached,
    survives the client, and nothing is piped.
11. **Link** (`link.rs`). States `Connecting`, `Ready`,
    `Reconnecting{retry_in}`, `Mismatch`, `Unresponsive`. Backoff 1, 2, 4, 8,
    16, 30, 30 s, reset after `hello`, with an injected clock. `version` and
    `peer` stop with no retry. Startup recipe steps 1 to 10: subscribe
    before `ls`, queued events applied after the snapshot in order.

PR 2 is split again by the 400-line rule if it outgrows it: 7 to 9, then 10
and 11.

### PR 3: conformance

12. **Adapter** (`examples/conformance.rs`). Reads the three env vars and the
    case file, plays the steps through the client, prints the result lines.
    Run locally against `aval ctl conformance --protocol 1` if an `aval`
    v0.6.0 binary is present; otherwise CI settles it.
13. **CI job** `conformance` in `.github/workflows/rust.yml`: Go,
    `go install github.com/alvaroofernaandez/aval/cmd/aval@v0.6.0`, build the
    adapter, run the suite. The first run confirms the install path.

## Checks per PR

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `scripts/check-docs.sh`

## Result

Tasks 1-13 done on 2026-12-10, in three chained branches, none pushed:

- `feat/protocol-wire`: plan, path, framing, types, fake core.
- `feat/protocol-client`: connections, seq/resync, spawn, link
  (+1242/-5 without the lock: a size exception, the split the issue sets).
- `ci/protocol-conformance`: `Connection::call_value` and `events` (raw
  events, so the adapter passes them on unchanged), the adapter, the CI job.

Checks on `ci/protocol-conformance`:

- `cargo fmt --all --check`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo test --workspace`: 56 passed, 0 failed, 0 ignored.
- `scripts/check-docs.sh`: exit 0.
- `aval ctl conformance --protocol 1 -- target/debug/examples/conformance`
  with `aval` built from tag v0.6.0: 7/7 ok, exit 0. The CI job's
  `go install` path is unconfirmed until its first run.

Not covered: `Connection::open` does not check that hello repeats the
version; the fake core does not refuse two `@names` with the same value.

## Risks

- The `request-ids` case may need concurrent requests on one connection;
  PR 3 settles it, and PR 2 keeps ids monotonic per connection so either
  answer fits.
- The `go install` path of aval v0.6.0 is unverified until the first CI run.
- A login shell that prints or hangs: the 10 s timeout and a marker around
  `env -0` output bound it.

## Out of scope

- UI for the connection states (#32).
- New core methods: gaps G1, G2, G3 (aval#409, #410, #411). The crate docs
  say the client has no method for them.
