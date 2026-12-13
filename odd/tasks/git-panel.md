# Git panel (#19)

Issue #19: the right-sidebar git panel: changes of the current space, history,
branches, and a commit through preview, decide, run, result. Boards `Git`;
copy in `design/copy.md`; action `git.open` (leader `g`) goes Pending to Open.

## Goal

A user of the running app presses `g` (leader) or picks "Abrir Git", sees the
branch and the staged and unstaged files of the focused pane's repository,
commits staged files after a preview, and switches branch. The app never
pushes.

## Size and split

Chained PRs, each under about 400 changed lines (aval-work-units):

- **0 `feat/git-00-plan`:** this plan and its deck.
- **1 `feat/git-01-parsers`:** `core::git` pure parsers (status v2 `-z`,
  numstat), preview totals, commit-readiness rule, Cambios rows and header
  text; catalog keys.
- **2 `feat/git-02-runner`:** the runner that spawns `git` read-only and the
  Cambios view; temp-repo test.
- **3 `feat/git-03-open`:** `git.open` Pending to Open, the frame mount,
  refreshes on open, window focus and `diff.changed`; host cases.
- **4 `feat/git-04-commit`:** stage and unstage (`s`, row button), the commit
  flow in `core::git` (preview, run, result, failure), the modal, the runner's
  writes; temp-repo tests. May split in two if over 400 lines.
- **5 `feat/git-05-branches`:** `git branch --list` and `git log` parsers,
  relative date text, the Ramas and Historial tabs, `git switch`.

## Facts read before planning

- The issue says core has no diff-changed event; main now has `review.watch`
  and `diff.changed` (docs/core-contract.md, protocol `Event::DiffChanged`,
  `features/review/follow.rs`). The panel reuses `follow::watch`: still no
  timer. Terminal-exit and `agent.state` triggers are not wired separately:
  `diff.changed` covers what they would catch (unverified against a live core).
- The review feature reads diffs through core (`review.diff`); this panel
  runs `git` itself (D11) and does not duplicate that view.
- The right column holds the agents panel today. The git panel takes the same
  column while open (one right panel at a time), so no layout rewrite.
- Linux maps cmd to ctrl: `git.open` stays a leader-only action (`g`), so no
  chord can steal a shell key. Inside the panel `s` and arrows act only while
  the panel has focus; the commit chord `cmd-enter` is panel-local.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Parsers, totals and the commit flow are pure in `core::git` | Tested without GPUI or git | Logic in the view |
| The runner is a small trait over `git` argv | Tests use a real temp repo, views a fake | Mocking the process |
| Reads on the background executor | `git` blocks | Spawning on the UI thread |
| No push, force or discard anywhere in the runner | Out of scope and a hard rule | A generic `run(args)` |

## Steps

1. PR 1 RED `parses_status_v2_branch_and_files`, then numstat, totals, rule.
2. PR 1 runner, panel view, frame wiring, keys gate, es.toml keys.
3. PR 2 and 3 as above.

## Not done in this task

Anything core cannot give: none missing for the read path. Unverified: the live
`diff.changed` refresh and the Metal look against `design/out/Git`.
