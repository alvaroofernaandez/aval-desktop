# Diff review with per-line comments (#6)

Issue #6: a review view shows the working diff of an agent's repository, lets
the user comment per line and sends all comments to an agent in one message.

## Goal

Open the view on a repository: files grouped, diff in blocks, a comment on any
line, one send to the chosen agent. Comments live in core, so closing the view
keeps them. The view refreshes when the diff changes.

## Facts read before planning

- aval `docs/core-protocol.md` (main, G7 merged): `review.diff {cwd[,path]}`,
  `review.ls`, `review.add`, `review.edit`, `review.rm`, `review.send` exist;
  `review.watch {cwd}` is valid only on a subscribed connection and its reply
  interleaves with events; `diff.changed {root}` at most 1/s per root;
  `review.unwatch` or a hang-up ends the watch. `root` is the path as git
  prints it (`/private/var/...` on macOS).
- `review.send` pastes one message into the agent and deletes exactly those
  comments; `agent_busy`, `not_running`, `ambiguous`, `not_found` keep them.
  So no `send` to the terminal is needed: core owns the message.
- `review.diff` has no staged/unstaged split: one group "Cambios" plus
  "Sin seguimiento" (untracked) until core adds it (issue hypothesis).
- `crates/protocol` already has the `Review*` request types; it lacks
  `review.watch`, `review.unwatch` and the `diff.changed` event. `Connection`
  consumes itself in `events()`, which drops responses: the watch needs a
  reader that keeps both.

## Size and split

About 1800 changed lines, five chained PRs (aval-work-units):

- **1 `feat/review-01-diff-model`:** `crates/core/src/review.rs`: file groups,
  block detection from rows, comment keys and targets, labels; copy in `es.toml`.
- **2 `feat/review-02-drafts`:** comment editor, block marks, agent picker and
  send gate.
- **3 `feat/review-03-watch`:** protocol: `ReviewWatch`, `ReviewUnwatch`,
  `Event::DiffChanged`, a `Watch` on one subscribed connection that reads
  events and replies on the same reader; fake-core fixtures.
- **4 `feat/review-04-session`:** app: `features/review/session.rs`, the
  controller over a `ReviewCore` trait (diff, comments, send, watch or poll),
  tested against a fake; counts requests (poll before G7, none after).
- **5 `feat/review-05-view`:** the view (diff virtualised, aside, editor,
  picker), tokens and copy only, visual cases against `Review`, bench
  `diff-2000`, a mountable entry point.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `review.send` for the message | Core builds it and deletes the comments atomically | `send` with our own text |
| Watch on its own subscribed connection | Requests stay answered in order on another | Mixing it with the request connection |
| One reader for replies and events | The Go client's `call` drops events during a call | Reusing `events()` |
| Accept/reject kept in the model, not sent | No core method (issue hypothesis) | Inventing one |
| A small mount entry point, no `frame.rs` rewrite | Other agents are changing it | Wiring the layout |

## Steps

Per PR: RED (a test failing on its assertion), GREEN, refactor, then
`cargo fmt`, `clippy -D warnings`, tests, `scripts/check-docs.sh`.
