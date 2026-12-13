# Kanban of agents (#13)

Issue #13: a four-column board ("Por hacer", "En curso", "Revisión",
"Terminado") of the repo's GitHub issues and of the agent tasks. A move asks
first and writes to GitHub only after "Mover y actualizar". Boards:
`design/canvas/Kanban.dc.html`. Blockers #5 (agents list) and #36 are closed.

## Goal

The user sees issues and agent tasks by state, agent cards move on their own
as core reports `agent.state`, and moving a card updates GitHub through `gh`
after a confirm.

## Size and split

Chained PRs, each under about 400 changed lines (aval-work-units):

- **1 `feat/kanban-01-model`:** this plan and its deck; pure `core::kanban`:
  issue and task cards, the column rule, `gh` JSON parsing, the board built
  from issues, tasks and the agents `Roster`; catalog keys.
- **2 `feat/kanban-02-board`:** `features/kanban/`: the `gh` runner behind a
  trait (fake in tests), the read-only board view with loading, empty and
  error states, `kanban.open` action, mounted over the pane area.
- **3 `feat/kanban-03-move`:** the move planner (labels to add and remove), the
  confirm modal, the `gh issue edit` write, restore on failure, keyboard
  moves (left, right, Enter).
- **4 `feat/kanban-04-start`:** dragging a "Por hacer" card to "En curso"
  starts its agent: `task.new`, then `run`. Closes #13 only if every
  criterion holds.

## Facts read before planning

- `task.new {cwd, name, base?}`, `task.ls {cwd}` and `TaskInfo` exist in
  `crates/protocol`; `run` and `agents` too. A run file (core contract, 11)
  maps a task item to a terminal; the desktop reads it, no method exists.
- `core::agents::Roster` already follows `agent.state` with no polling; the
  board reads it, it keeps no second copy of agent states.
- No `gh` code is in main. The app runs `gh` itself; the issue marks this as
  a hypothesis the owner confirms.
- No `en.toml` on main: only `es.toml` gets keys.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Column rule is pure in `core::kanban` | It is a criterion with a test | Rule inside the view |
| The board borrows the agents `Roster` | One source of agent state, no polling | A second state map |
| A task done without a PR stays "En curso" | The issue only names done with a PR | Guessing "Revisión" (assumption) |
| `gh` behind a trait | Tests use a fake `gh` | Spawning the real binary in tests |
| Terminal of a task passed in by the caller | Run files are read in the app | File reads in core |

## Steps

1. RED `open_issue_with_review_label_is_in_review`, then the rule.
2. `closed_issue_is_done`, `agent_state_moves_task_card`, `gh` JSON parsing.
3. Catalog keys and the key-usage test stay green.
4. PR 2 to 4 as above, each RED first.

## Gates

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Not verified

Never run against a real core or a real `gh`; the agent command and UI-mode
key from #17 are a hypothesis until that issue lands.
