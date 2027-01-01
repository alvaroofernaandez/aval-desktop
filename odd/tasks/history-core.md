# History from core, resume and new conversation (#41)

Follows `history.md` (T1-T3 built the picker). Today the picker is empty in
practice: nothing writes records to the desktop store except a rename, the
`aval history` reader has no caller, and `Resume` and `NewWith` do nothing.

Worktree `.claude/worktrees/history-core`. Needs aval#507 (`history.search`).

## Facts read before planning

- `history.search {query?, cwd?, limit?, before?}` -> `{rows: [{id, agent, cwd,
  project, excerpt, last, resume, here}], more}`. An empty query lists newest
  first; `limit` is at most 200; there is no total.
- Core matches the words of every prompt of a session. `history::list` scores the
  title and the first prompt only, so it would drop rows core found.
- `here` covers subfolders of the repository; `list` compares `project` with the
  workspace path for equality.
- The first read of a core without an index can take tens of seconds (41 s
  measured). `Connection::call` has no timeout, so the read needs a thread of its own.
- `AcpClient::call` keeps the updates that arrive before its answer, and `run`
  reads them next: a replay during `session/load` reaches the transcript.
- The list is `overflow_hidden`: rows past the box cannot be reached.
- The frame holds one conversation at a time. Starting another drops it, and its
  agent with it, as switching agent already does.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Remove the `aval history --json` reader | No caller, and core replaces it; its own comment says so | Keeping it for older cores |
| A core without `history.search` shows the desktop's own rows only | Same rule as the hub cards | An error line |
| Ask core for 200 rows and draw them 50 at a time | Fewer calls; "50 de 200+" stays honest when `more` is true | Inventing a total |
| Core's match keeps a row listed, below the rows that score here | Core searched the whole session | Searching twice with two answers |
| The resume uses the row's own folder | `session/load` needs the folder the session ran in | The focused pane's folder |
| An agent that does not offer `loadSession` ends in a visible notice | The person must know nothing was resumed | Silently starting a new session |

## Tasks (one PR each, TDD)

- [x] **T1a** `feat/history-06-core-read`: the protocol request and its fixture, the
  found rows in `core::history`, the read that replaces `history_cli`.
- [x] **T1b** `feat/history-06-picker`: the picker fed by core with a debounce, loading
  and error states, older pages through `before`, a list that scrolls to the selection.
- [x] **T2a** `feat/history-07-load`: the driver starts with `session/new` or
  `session/load`, and says when the replay ended or the session could not load.
- [x] **T2b** `feat/history-07-resume`: `Resume` opens the conversation in the row's
  folder, or shows it if it is the open one; `NewWith` starts one and sends the text.
- [x] **T3** `feat/history-08-own-records`: a conversation started here is recorded
  (title, first answer line, turns, last time), so agents other than Claude Code
  appear too.
- [x] **T4** `test/history-09-visual`: the History board's five scenes, dark and light.
  Comparing them found what no test saw: nobody reported the mouse, so the rename and
  delete icons never came; the delete question was 120 px too low and stretched to the
  window's end; a search's matched words broke the second line into several, over the
  rows next to it.

## Unverified

- No real agent has run `session/load` through `aval acp` (aval#471 waits for the
  owner's agent login). T2 is proven against the fake agent only.
- That the ACP session id of Claude Code is the id of its transcript.

## Out of scope

- Several conversations at once, and "open in another tab" for other projects.
- Deleting the transcript file: a delete stays a tombstone.
- The list's scrollbar: the board draws one, the app scrolls without it.
