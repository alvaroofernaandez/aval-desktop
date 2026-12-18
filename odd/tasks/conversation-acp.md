# Native conversation over `aval acp` (#39)

The desktop talks to an agent through `aval acp -- <agent>`, a stdio proxy
that speaks ACP (newline JSON-RPC 2.0). No real agent can run a turn here
(`gemini --acp` refuses `session/new` without credentials), so the whole
feature is driven by a fake ACP agent.

## Goal

An ACP client in `crates/protocol/src/acp/`, a pure transcript reducer in
`crates/core/src/conversation.rs`, and the first views, with every wire shape
marked by how known it is.

## Facts read before planning

- Source of truth: aval `docs/acp-conversation.md` (commit 7df19ec6, branch
  `docs/acp-conversation` in aval, not yet on its main).
- **tested** (aval tests): the proxy forwards everything; the client keeps one
  session id; `_aval/relay {sessionId, from, to, tokens}` arrives before the
  forwarded prompt; the agent ends when stdin closes.
- **observed** (gemini-cli 0.34.0): `initialize` answers `protocolVersion` 1,
  `agentCapabilities.loadSession`, `authMethods`; `session/new` `{cwd,
  mcpServers}` answers `{sessionId}` or error `-32000`.
- **hypothesis**: `session/prompt`, `session/cancel`, `session/load`, every
  `session/update` kind, `session/request_permission`, helper nesting.
- Terminal, fs and plan-entry shapes are not in the profile at all.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Hypothesis wire shapes live in `acp/hypothesis.rs` and `conversation.rs` reads them through `Update` only | a real capture changes one file | Spreading the shapes |
| Blocking std I/O, one reader thread, `mpsc` | same model as the core client (#31) | An async runtime (ADR 0003 pending) |
| The fake agent reuses `fake::Script` over `UnixStream::pair()` | one fixture format for core and agent | A second player |
| Helper nesting read by one function, `parent_of` | profile lists three candidates | A fixed field |
| Closing the client closes stdin, waits a grace, then kills | the profile guarantees exit on stdin close | Kill at once |

## Tasks (chained PRs, each under 400 changed lines)

- [x] **PR 1 messages**: JSON-RPC lines, `initialize` answer, `_aval/relay`.
- [x] **PR 2 client**: reader thread, `initialize`, `session/new`, child
  lifecycle, fake agent, fixtures.
- [x] **PR 3 hypothesis seam**: prompt, cancel, load.
- [x] **PR 4 wire**: the update model and its reader (hypothesis).
- [x] **PR 5 reducer**: items, grouping of finished steps, thought folding.
- [x] **PR 6 notices**: stop reasons and the notice strings.
- [x] **PR 7 turn**: footer and the state light.
- [x] **PR 8 groups**: the folded summary line.
- [x] **PR 9 permission**: model, receipts, answer over the fake agent.
- [x] **PR 10 terminals**: `terminal/*` onto core run, wait and kill.
- [x] **PR 11 helpers**: six states, stop request, quit counts.
- [x] **PR 12 views**: permission card, notice line, LED mapping.

## Not built (reported, not hidden)

New-conversation screen, shell view, transcript view, command card, helper
cards and sidebar list, plan island, markdown answers, live wiring of the
client to the window, initial focus on "No permitir", the config key of the
helper setting, the stderr tail for "Ver detalles", the log-sink test, visual
check against `design/out`, `#[gpui::test]` views. Core needs: see the PR.
