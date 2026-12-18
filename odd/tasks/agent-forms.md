# Agent forms for permissions and secrets (#14)

Issue #14, area conversation. Blockers closed: #36 (docked card, receipt,
title-bar counter) and aval#412 (G4: `kind`, `msg`, `tool` on `blocked`).

## Goal

What an agent asks through core (`ui.show` kind `form`, and the proposed
`secret`) shows in the #36 docked card, and the answer goes back with
`ui.answer`. A secret value never travels in an answer, a log or the app's
UI: the person types it into an app-owned core terminal that runs
`aval secrets set NAME` with echo off.

## Facts read before planning

- `form` exists in core: payload `{title?, fields: [{name, label?, type:
  text|bool|choice, options?}]}`; the answer is an object keyed by field name
  (aval `internal/core/genui/kinds.go:54`). A second answer to one revision
  gives `bad_request`; a changed revision gives `stale` (contract section 7).
- `ui.shown` and `ui.ls` already reach `FrameView::on_ui_shown`; only
  `checklist` is drawn. The panel carries no terminal: core does not say which
  agent asked.
- `aval secrets set NAME` reads one line from stdin and stores it
  (aval `cmd/aval/secrets.go:183-195`). It does not turn echo off, so in a PTY
  the value would be echoed into core's replay. `aval secrets gen NAME
  [--length N]` exists.
- `secret`, `guard_ask`, `plan_gate` and `choice` kinds are proposed (P1): core
  does not send them. The ACP wire is #39, still open.
- #36's `CardView` (core) and `card::dock` (app) draw a pending card, a receipt
  and a stale line from three button roles: `Once` primary, `Always`
  secondary, `Deny` outlined.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `dialogs::ask` in core builds a #36 `CardView` per ask | one card, one receipt, tested without a window | a second card component |
| Each ask maps its buttons onto `Choice` roles; `Ask::press` reads them | the card already draws those three roles | new button kinds in the view |
| The secret ask type holds no value at all; its answer is `{name, saved}` | the value cannot leak from a type that has no place for it | a masked field zeroed after use |
| The value is typed in an app-owned core terminal: `sh -c 'stty -echo; exec aval secrets set "$1"'` | the CLI reads stdin; echo off keeps it out of the screen and core's replay | `send`ing a value the app held |
| That terminal is drawn inside the card and hidden from the panes; it is killed when it exits | the person types into it in place; nothing is left in the layout | a new tab |
| A panel ask docks over the focused pane | core does not say which terminal asked (gap below) | guessing the agent |
| An unknown kind shows title, "Ver detalles", "No permitir"; "No permitir" sends nothing | its answer shape is unknown; never approve | answering `{}` |
| Logs carry the kind and the outcome only | docs/build.md Logs | the answer or the field names |

## Tasks

Chained PRs under 400 changed lines each, the first on `main`:

- `feat/agent-forms-01`: this plan and its deck.
- `feat/agent-forms-02` (core): `dialogs::ask::Ask` and its card view for a
  kind the app does not know. RED it offers only "No permitir" and "Ver
  detalles", with the focus on "No permitir". Esc denies. Decision cards keep
  no focus ring, because they take no keys.
- `feat/agent-forms-03` (core): the `form` kind. RED form fields answer by
  name. A stale re-show keeps the typed values of fields that still exist with
  the same type, and says "Ha cambiado la pregunta; responde otra vez".
- `feat/agent-forms-04` (core): answer outcomes and the `secret` kind. RED
  `bad_request` is a receipt, not an error, and `stale` asks again. RED
  `crates/core/tests/dialogs.rs::ask::secret_answer_has_no_value`: the answer
  is `{name, saved}`.
- `feat/agent-forms-05` (core): ACP permission content. RED the options
  become "Permitir", "Permitir siempre en esta carpeta" and "No permitir". The
  reply is the `optionId`, or `cancelled` on Esc.
- `feat/agent-forms-06` (app): the `ui.answer` link over the fixtures
  `ui-form.jsonl` and `ui-form-stale.jsonl`, and the card parts (tool label,
  note, focus ring, body).
- `feat/agent-forms-07` (app): `FrameView` keeps the asks and docks the oldest
  over the main area. It counts them in the title bar and answers through
  `ui.answer` off the UI thread. Host tests for focus, Esc, two asks and
  checklist routing.
- `feat/agent-forms-08` (app): the form fields and their keys (Tab, typing,
  Space, Enter). Host tests for a typed answer and a stale re-show.
- `feat/agent-forms-09` (app, secrets): `run` the echo-off wrapper, draw its
  terminal in the card, `wait` for its exit, `kill` it, then answer
  `{name, saved}`. "Generar 32 caracteres" runs
  `aval secrets gen NAME --length 32`. Tests over the fake core. `Closes #14`.

## Not in this plan

- `guard_ask`, `plan_gate`, `choice` and the done-gate notice: core does not
  send those kinds (issue #14, out of scope item 3). They show the unknown-kind
  fallback until it does.
- The ACP wire and its fake agent: #39. The permission content is built and
  tested in core only.
- Visual cases for AsksAgent, Forms and SessionPermission: `design/out` has
  only DecisionQueue.

## Core gaps to file

- `ui.shown` and `ui.ls` should carry the caller's `terminal` so a panel ask
  docks over its own agent.
- `aval secrets set` should turn echo off when stdin is a terminal.

## Safety

No value of a secret is held, sent in an answer, logged or drawn. The ask log
line is `ask kind=<kind> outcome=<outcome>`.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.
