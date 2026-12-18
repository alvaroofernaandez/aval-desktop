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

- [ ] **PR 1 messages** plan, deck, JSON-RPC lines, `initialize` answer,
  `_aval/relay`, build.md Layout row. RED first: `a_response_with_a_result_parses_by_id`.
- [ ] **PR 2 client** reader thread, `initialize`, `session/new`, child
  lifecycle, fake agent, fixtures. RED first:
  `initialize_reads_version_and_sessions_are_created`.
- [ ] **PR 3 hypothesis seam** prompt, cancel, load, update kinds.
  RED first: `cancel_is_a_notification_without_id`.
- [ ] **PR 4 reducer** transcript items, step grouping, notices.
  RED first: `groups_two_finished_steps`.
- [ ] **PR 5 turn state** footer, derived LED, i18n es and en.
- [ ] **PR 6 permission and terminals** option mapping, Esc, `terminal/*`
  onto core calls.
- [ ] **PR 7 helpers** six states, stop modal, quit warning, `Closes #39`.

## Not built (reported, not hidden)

New-conversation screen, shell view, markdown answer rendering, visual check
against `design/out` (no PNGs here), `#[gpui::test]` views. Core needs:
see the final report.
