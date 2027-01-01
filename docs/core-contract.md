# aval core contract

The contract aval desktop builds against. An agent can write the protocol
client from this file alone.

Every fact has a source as `path:line`. Paths are in the aval repository at
the pinned tag, unless they start with `docs/adr/`, which is this repository.
Facts marked `observed` were also checked against a `v0.6.0` build on
2026-12-08. Lines that start with `unverified:` were not settled.

## 1. Pin

| Item | Value |
| --- | --- |
| Tag | `v0.6.0` |
| Commit | `17bd20da472a03642be63242339701d6ac4ae704` |
| Protocol version | `1` (`internal/core/api/protocol.go:15`) |
| Sources | `https://github.com/alvaroofernaandez/aval/blob/v0.6.0/` |

Append a `path` from this file to the sources link to read it.

The protocol is not part of aval's public contract. `docs/contract.md:142-143`
lists `docs/core-protocol.md` under "Not part of the contract". Only the
protocol version and the conformance cases (section 13) protect the desktop.
Pin the tag and re-read this file when the pin moves.

## 2. Transport

- **Kind.** A unix stream socket. Each line is one JSON object ending in
  `\n`. It is not JSON-RPC 2.0: there is no `jsonrpc` member, and error codes
  are strings (`internal/core/api/protocol.go:22-41`).
- **Socket path.** If `$XDG_RUNTIME_DIR` is an absolute path, the socket is
  `$XDG_RUNTIME_DIR/aval/core.sock`. Otherwise it is `core.sock` in the state
  directory (`internal/core/api/protocol.go:113-120`).
- **State directory.** `$XDG_STATE_HOME/aval/core` if that variable is an
  absolute path, else `~/.local/state/aval/core`
  (`internal/core/model/store.go:36-46`, `cmd/aval/ctl.go:270-278`).
- **macOS default.** Core reads only these variables, so macOS has no special
  path. With neither variable set the socket is
  `~/.local/state/aval/core/core.sock`. observed: with `HOME` set and no XDG
  variables, the socket was `$HOME/.local/state/aval/core/core.sock`.
- **Override.** `aval ctl --socket PATH serve`. The flag comes before the
  subcommand (`cmd/aval/ctl.go:35-45`). The desktop does not use it.
- **Mode.** The socket is `0600`. Its directory is `0700`
  (`internal/core/api/server_unix.go:96-122`). observed.
- **Peer check.** Core compares the uid of the peer with its own. Linux uses
  `SO_PEERCRED` (`internal/core/api/peer_linux.go:8-14`). macOS uses
  `LOCAL_PEERCRED` (`internal/core/api/peer_darwin.go:9`). A refused peer
  gets a `peer` error for every request, then the connection closes
  (`internal/core/api/server_unix.go:281-307`). The error carries the id of
  the request, not `0`. The conformance case models it with id `0`
  (`internal/core/api/conformance/v1/handshake-peer-refused.json`). During
  connect, treat a `peer` error with either id as fatal.
- **One core per user.** `aval ctl serve` takes `flock(LOCK_EX|LOCK_NB)` on
  `core.lock` in the state directory. The socket may live elsewhere when
  `XDG_RUNTIME_DIR` is set. A second server exits with
  `aval core: already running on <dir>` and status 1
  (`internal/core/api/server_unix.go:75-94, 126-139`). observed. A stale
  socket file is removed on start, which is safe because the lock is held
  (`internal/core/api/server_unix.go:96-122`).
- **Framing.** One JSON object per line. A request is
  `{"id":N,"method":"...","params":{...}}`. `params` may be absent. `id` is an
  unsigned integer (`internal/core/api/protocol.go:22-41`). observed: a
  string `id` gets `bad_request` with id `0`.
- **Response.** `{"id":N,"result":...}` or
  `{"id":N,"error":{"code":"...","message":"..."}}`.
- **Event.** `{"event":"...", ...}` with no `id`
  (`internal/core/api/queue.go:20-32`).
- **Binary data.** `[]byte` fields (`data`, `tail`) are base64
  (`internal/core/api/terminal.go:49-66`).
- **Max line.** `MaxLine = 1<<20` bytes (`internal/core/api/protocol.go:18`).
  Core reads requests with a scanner capped at that size
  (`internal/core/api/server_unix.go:344-366`). A longer request line ends
  the read loop, closes the connection and sends no reply. observed: a line
  of 1 MiB plus 40 bytes closed the connection with no reply, and a line of
  exactly 1048576 bytes was served.
- **Responses are not capped.** `review.diff` with a path and `wait` with a
  big tail can exceed 1 MiB. The Go client caps its reader at 1 MiB
  (`internal/core/client/client.go:30`). The desktop reader must not cap
  lines.
- **Environment of children.** Core sets no environment on the terminals it
  spawns, so they inherit the environment of the core process
  (`cmd/aval/ctl_pty.go:20-49`). observed: a core started without `TERM`
  gave its children `TERM=dumb`. The desktop passes `PATH`, `HOME` and `TERM`
  when it spawns core (section 3).

## 3. Lifecycle

### Start

1. Connect to the socket (section 2) and send `hello`.
2. If the socket is absent or refuses the connection, spawn
   `aval ctl serve`:
   - detached, in a new session (`setsid`);
   - stdin from `/dev/null`;
   - stdout and stderr to a file, never a pipe;
   - with the environment resolved by
     [ADR 0002](adr/0002-core-over-its-unix-socket.md).
3. Poll the socket every 50 ms for up to 5 s, then connect again. These two
   numbers are desktop choices, not core values. observed: the socket
   appeared 0.6 s after spawn on an empty state directory.
4. After 5 s, show the "aval no responde" state.

`aval ctl serve` takes no other arguments (`cmd/aval/ctl.go:107-110`). It
runs in the foreground, loads `notify.toml` before it listens and refuses to
start on an invalid file (`cmd/aval/ctl_serve_unix.go:19-47`). It prints
`aval core listening on <socket>` to stderr
(`internal/i18n/catalog_cli_en.go:214`). observed.

The spawn takes no flag that picks a socket path, so the desktop and core
resolve the path from the same environment.

### What survives a client hang-up

- The terminals and their processes. They live in the core process.
- The model: workspaces, tabs, panes (`internal/core/api/terminals_unix.go`).
- Panels from `ui.show`, as long as core runs.

Per-connection state ends with the connection:

- the subscription;
- the `focus` hold (`internal/core/api/server_unix.go:272-274`);
- a pending `wait` or `ui.wait`: it is answered with `internal` and the
  message "the client hung up" when the connection is gone
  (`internal/core/api/terminals_unix.go:269-300`).

### What survives a core restart

- The model, from the journal and the snapshot
  (`internal/core/model/store.go:194-211`).
- The last 16 KiB of output of each terminal, in the model
  (`internal/core/model/model.go:21`). observed: after a restart,
  `subscribe` with `replay` returned the saved tail of the exited terminals.
- Not the processes. Stopping core kills every terminal and waits for them
  (`internal/core/api/server_unix.go:161-191`). Each one is recorded
  `exited`. observed: a terminal killed by the stop came back as `exited`
  with code 137.
- Not the terminals as running, unless `run` had `restart: true` (G3,
  aval#411, aval `docs/core-protocol.md`). Such a terminal comes back
  `restoring` and then `alive` as a new process, in id order; if its command
  does not start it is `exited` with code 127. Without `restart`, and after
  `kill`, it comes back `exited`.
- `restoring` to `alive` is a new stream: `seq` restarts at 0 and the replay
  buffer is empty. The desktop clears that pane and reads `terminal.output`
  from seq 0; core sends no `terminal.resync`. The saved 16 KiB tail is
  replayed only to a client that attaches while the state is `restoring`.
- Not the panels, and not any `focus` hold. Panels are in memory
  (`internal/core/api/ui_unix.go:19-48`).
- Not the terminal ids as live handles. The ids stay in `ls` as `exited`.

### How core stops

- `SIGINT` or `SIGTERM` calls `Server.Close`, which closes connections, kills
  every terminal, writes the snapshot and releases the lock
  (`cmd/aval/ctl_serve_unix.go:34-46`,
  `internal/core/api/server_unix.go:161-191`). observed: exit status 0 and
  the socket file removed.
- The desktop never stops core. Quitting the app closes its connections and
  nothing else.
- A core that dies without `Close` leaves a socket file. The next start
  removes it (`internal/core/api/server_unix.go:96-122`).

## 4. Handshake and message shapes

- The first request on every connection is `hello` with `{"version":1}`. The
  result is `{"version":1}` (`internal/core/api/server_unix.go:319-325`,
  `internal/core/api/protocol.go:66-68`).
- Any other first request gets `handshake` and the connection closes.
  observed.
- A `hello` with another version gets `version` ("the client speaks version
  N, this core 1") and the connection closes. observed.
- A second `hello` on a ready connection with version 1 is answered with the
  same result. A second `hello` with a bad version closes the connection.
- A line that is not valid JSON gets `bad_request` with id `0`. Before
  `hello` the connection then closes. After `hello` it stays open. observed.
- An unknown method gets `bad_request` `unknown method "x"`
  (`internal/core/api/server_unix.go:302-303`). observed.
- `id` `0` is accepted and answered with id `0`. The desktop never sends it.
  observed.
- Match a response to its request by `id`. An error with id `0` was not
  matched to a request. The Go client treats it as the error of the current
  call (`internal/core/client/client.go:66-71`). During connect, do the same.
- Requests on one connection are answered in the order they arrive, except
  that `wait` and `ui.wait` hold the connection (section 6).
- `TerminalInfo` is `{id, command[], cwd, state, exit_code, parent?,
  workspace?}` (`internal/core/api/protocol.go:71-79`). `state` is `alive`,
  `restoring` or `exited` (`internal/core/model/model.go:15-17`).
  `exit_code` is always present. observed: it is `0` for a live terminal.
- `ProviderUsage` is `{provider, spend_usd|null, tokens, window,
  share_percent|null, limit_source}`. `limit_source` is `status_line`,
  `session_file` or `none` (`internal/core/api/protocol.go:82-98`).

## 5. Errors

Codes are in `internal/core/api/protocol.go:51-58`,
`internal/core/api/terminal.go:24-32`, `internal/core/api/review.go:4-7`,
`internal/core/api/task.go:5-6` and `internal/core/api/ui.go:10`.

The desktop shows its own copy for each code, from the copy deck. It never
shows `message` as UI copy. It logs `message` with the method and the id.

| Code | Core sends it when | Desktop does |
| --- | --- | --- |
| `version` | `hello` names a protocol other than 1 | Stop. Show "aval necesita actualizarse". Do not retry. |
| `handshake` | The first request is not `hello` | Bug. Log, close, reconnect once. |
| `peer` | The socket belongs to another user | Stop. Show "aval no responde" with the socket path in the log. Do not retry. |
| `bad_request` | Bad JSON, bad params, unknown method, `subscribe` twice, `run` with no command, a repeated `ui.answer`, git errors in `task.*` and `review.*` | Bug in the client, except the git cases. For `task.*` and `review.*` with a path that is not a repository, show the "not a repository" state. Otherwise log and show the generic error. |
| `not_found` | An unknown terminal, panel, task, file or comment, or a `review` target that is not a running agent | Refresh the model with `ls`, then show the gone state for that item. |
| `not_running` | `send` or a `run` parent that has exited, or `review.send` to an exited terminal | Mark the terminal exited in the view. Do not retry. |
| `timeout` | `wait` or `ui.wait` ran out of `timeout_ms` | Not an error. Call again if the screen still needs the answer. |
| `stale` | `ui.answer` or `ui.wait` names an old `rev` of a panel | Drop the answer. Show the newer revision from the `ui.shown` event. |
| `has_children` | `kill` of a terminal with live sub-agents and no `children`; `task.rm` of a worktree where terminals run (aval#508), their ids in `data.terminals` | `kill`: ask the person, and send it again with `children:true` on yes. `task.rm`: say how many run and offer to show the first. |
| `agent_busy` | `review.send` to an agent that is `working` or `blocked` | Show the "agent is busy" state. The comments stay. |
| `ambiguous` | `review.send` with several agents and no `terminal` | Ask which agent, then send with `terminal`. |
| `dirty` | `task.rm` of a worktree with uncommitted changes | Show the destructive modal for a dirty task. |
| `spawn` | The command could not start. The terminal is recorded `exited` with 127 | Show "could not start" with the command. No retry. |
| `internal` | Anything else, a closing core, or a `wait` whose client hung up | Log. For a read, retry once after 1 s. For a write, show the error and do not retry. |

Where the codes come from:

- `has_children`, `not_running`, `timeout` and `spawn`:
  `internal/core/api/terminal.go:24-32`.
- `ui.*`: `internal/core/api/ui_unix.go:19-110`.
- `task.*` mapping: `internal/core/api/task_unix.go:13-23`. A name or base
  that is not valid gives `bad_request`. `ErrNotFound` gives `not_found`.
  `ErrDirty` gives `dirty`.
- `review.*` mapping: `internal/core/api/review_unix.go:31-41`. Not a
  repository or an invalid input gives `bad_request`. No file, no comment or
  no agent gives `not_found`. A working or blocked agent gives `agent_busy`.
  Anything else gives `internal`.

Connection failures that carry no error code:

| Failure | Desktop does |
| --- | --- |
| Connect refused or socket absent | Run the start recipe (section 3). |
| End of stream on a subscribed connection | Reconnect with the backoff of section 10. |
| A queue that overflowed with events that cannot be dropped | Core closes the connection (`internal/core/api/queue.go:82-96`). Reconnect. |
| A request line over `MaxLine` | Core closes the connection with no reply. Bug in the client. |

## 6. Connections

Open three kinds of connection. Each one starts with `hello`.

1. **Requests.** One connection for every short call: `ls`, `run`, `send`,
   `kill`, `agents`, `usage`, `task.*`, `review.*`, `ui.show`, `ui.answer`.
   Calls are serialised on it, so no call may block.
2. **Subscribed.** One connection that sends `subscribe` and then only reads
   events. After the reply, core starts a writer goroutine, and the
   connection still answers requests, interleaved with events
   (`internal/core/api/server_unix.go:308-312`). The desktop does not send
   requests on it, so reads stay simple. A connection can subscribe once.
   The second `subscribe` gets `bad_request` "already subscribed"
   (`internal/core/api/events_unix.go:16-46`). observed.
3. **Waiting.** One dedicated connection per blocking call: `wait` and
   `ui.wait`. A blocking call holds its connection until the answer, the
   timeout or the hang-up (`internal/core/api/terminals_unix.go:269-300`,
   `internal/core/api/ui_unix.go:75-110`). Close the connection to cancel.
   The desktop sets `timeout_ms` on each call and calls again on `timeout`.

`focus` is per connection. Send it on the requests connection. Core keeps a
counter per connection and sends no notification while any connection holds
the focus. The hold is released when that connection closes
(`internal/core/api/agents_unix.go:52-68`,
`internal/core/api/server_unix.go:272-274`). Send `{"focused":false}` before
the window loses the focus and when the app quits.

## 7. Methods

There are 22: `hello` and the 21 in the map at
`internal/core/api/server_unix.go:227-254`. Params are JSON objects. Fields
with `?` are optional. Every list result is an array that is never `null`,
except where noted.

| Method | Params | Result | Errors | Source |
| --- | --- | --- | --- | --- |
| `hello` | `{version}` | `{version}` | `version` | `internal/core/api/server_unix.go:319-325` |
| `ls` | none | `TerminalInfo[]` | none | `internal/core/api/terminals_unix.go:88-103` |
| `run` | `{command[], cwd, parent?, workspace?, restart?, cols?, rows?}` | `{id}` | `bad_request`, `not_found`, `not_running`, `spawn`, `internal` | `internal/core/api/terminals_unix.go:105-152`, `internal/core/api/terminal.go:34-47` |
| `send` | `{id, data}` (base64) | `{}` | `bad_request`, `not_found`, `not_running` | `internal/core/api/terminals_unix.go:201-214` |
| `resize` | `{id, cols, rows}` (1 to 65535 cells) | `{}` | `bad_request`, `not_found`, `not_running` | aval `docs/core-protocol.md` (G2, aval#410) |
| `wait` | `{id, timeout_ms?}` | `TerminalInfo` plus `tail` (base64) | `not_found`, `timeout`, `internal` | `internal/core/api/terminals_unix.go:269-300`, `internal/core/api/terminal.go:55-66` |
| `kill` | `{id, children?}` | `{}` | `not_found`, `has_children`, `internal` | `internal/core/api/terminals_unix.go:217-244` |
| `subscribe` | `{terminals?[], replay?}` | `{}` | `bad_request` | `internal/core/api/events_unix.go:16-46`, `internal/core/api/queue.go:36-39` |
| `agents` | none | `[{terminal, state, since, spend_usd?}]` | none | `internal/core/api/agents_unix.go:31-49`, `internal/core/api/agents.go:7-12` |
| `usage` | none | `ProviderUsage[]` for the last 7 days | `internal` | `internal/core/api/usage_unix.go:9-19` |
| `focus` | `{focused}` | `{}` | `bad_request` | `internal/core/api/agents_unix.go:52-68`, `internal/core/api/agents.go:14-18` |
| `ui.show` | `{id?, kind, payload}` | `{id, rev}` | `bad_request`, `not_found` | `internal/core/api/ui_unix.go:19-48`, `internal/core/api/ui.go:21-33` |
| `ui.answer` | `{id, rev, answer}` | `{}` | `bad_request`, `not_found`, `stale` | `internal/core/api/ui_unix.go:50-73`, `internal/core/api/ui.go:35-40` |
| `ui.ls` | none | `[{id, kind, rev, payload, answered}]`, in creation order; `ui.shown` is not replayed, so call it after `subscribe` | none | aval `docs/core-protocol.md` (G5, aval#412) |
| `ui.wait` | `{id, rev, timeout_ms?}` | `{answer}` | `not_found`, `stale`, `timeout`, `internal` | `internal/core/api/ui_unix.go:75-110`, `internal/core/api/ui.go:42-53` |
| `task.new` | `{cwd, name, base?}` | `TaskInfo` | `bad_request`, `not_found` | `internal/core/api/task_unix.go:25-35`, `internal/core/api/task.go:8-35` |
| `task.ls` | `{cwd}` | `TaskInfo[]` | `bad_request` | `internal/core/api/task_unix.go:37-51` |
| `task.rm` | `{cwd, name}` | `{branch_kept}` | `bad_request`, `not_found`, `has_children`, `dirty` | `internal/core/api/task_unix.go:53-63`, `internal/core/api/task.go:37-41` |
| `review.diff` | `{cwd, path?}` | `{root, branch, files[]}`; with `path`, that file carries `rows[]` | `bad_request`, `internal` | `internal/core/api/review_unix.go:53-66`, `internal/diffreview/read.go:30-34` |
| `review.ls` | `{cwd, machine?}` | `Comment[]` (treat `null` as empty) | `bad_request`, `internal` | `internal/core/api/review_unix.go:68-82` |
| `review.add` | `{cwd, machine?, path, side, line, code, text}` | `Comment` | `bad_request`, `not_found`, `internal` | `internal/core/api/review_unix.go:84-98`, `internal/core/api/review.go:24-34` |
| `review.edit` | `{cwd, machine?, id, text}` | `Comment` | `bad_request`, `not_found`, `internal` | `internal/core/api/review_unix.go:100-114` |
| `review.rm` | `{cwd, machine?, id}` | `{}` | `bad_request`, `not_found`, `internal` | `internal/core/api/review_unix.go:116-129` |
| `review.send` | `{cwd, machine?, workspace?, tab?, terminal?}` | `{terminal, sent}` | `bad_request`, `not_found`, `not_running`, `agent_busy`, `ambiguous`, `internal` | `internal/core/api/review_unix.go:134-218`, `internal/core/api/review.go:51-66` |
| `review.watch` | `{cwd}` | `{}` | `bad_request` (not a repository, or the connection is not subscribed) | `internal/core/api/watch_unix.go` (aval#412, G7). Its reply interleaves with events: read both on one reader. |
| `review.unwatch` | `{cwd}` | `{}` | `bad_request` | `internal/core/api/watch_unix.go`. A hang-up also ends the watch. |

Notes on the table:

- `run` takes `restart` (default false) and `cols` with `rows`, both or neither;
  the pty starts at that size. The desktop sends `restart: true` and the size
  for every shell and agent it starts. `resize` ignores `not_running`: the
  terminal exited.
- `run`. An empty `command` gives `bad_request` "run needs a command". The
  workspace is `bg`, named "background", unless given. A workspace id that
  another kind owns gives `bad_request`. A `parent` that does not exist gives
  `not_found`, and one that exited gives `not_running`
  (`internal/core/api/terminals_unix.go:155-163`). Each new terminal gets a
  tab `tN.tab` and a pane `tN.pane`
  (`internal/core/api/terminals_unix.go:167-185`). observed: a spawn that
  fails (`spawn`) still leaves a terminal `exited` with code 127 in `ls`.
- `send`. `data` is raw bytes. Bracketed paste and `\r` are the caller's
  job.
- `kill`. An exited terminal is not an error. `children:true` kills the
  deepest first. Core sends SIGKILL to the process group
  (`cmd/aval/ctl_pty.go:60`), so the exit code is 137.
- `wait`. A terminal that already exited is answered at once, from the
  model. `tail` is the last 16 KiB. `timeout_ms` of `0` means no limit.
- `agents`. Sorted by urgency (`blocked`, `error`, `done`, `working`,
  `idle`), then `since`, then id
  (`internal/core/agentstate/agentstate.go:28, 62-81`).
- `usage`. `[]` when core has no usage source. The window is 7 days only
  (gap G9).
- `ui.show`. An empty `kind` or an invalid `payload` gives `bad_request`. An
  unknown `id` gives `not_found`. A new panel gets the id `uN`. Showing a
  panel again bumps `rev` and clears its answer. Core publishes `ui.shown` to
  every subscriber. List them with `ui.ls` after `subscribe` (G5).
- `ui.answer`. The answer must be valid JSON. A second answer to the same
  revision gives `bad_request`.
- `review.send`. With no `terminal`, core takes the only agent of the tab,
  or the only agent of the workspace when the tab has none
  (`internal/diffreview/logic.go:244-267`). It needs a `terminal` or a
  `workspace`, else `bad_request`. With no comments it gives `bad_request`.
  It writes `ESC[200~`, the text, `ESC[201~` and `\r` to the agent, then
  deletes the comments.
- `review.diff`. Needs `git` on the `PATH` of the core process. A git call
  times out after 30 s. It lists at most 500 untracked files and reads at
  most 1 MiB per file (`internal/diffreview/read.go`). A `Row` is
  `{kind, old?, new?, text}`. A `File` is `{path, old_path?, status, binary?,
  untracked?, add, del, rows?}`. A `Comment` is `{id, key, path, side, line,
  code, text}` (`internal/diffreview/logic.go:21-50`).
- `task.*`. A worktree path, branch and port come back in `TaskInfo`. The
  workspace of its agents is `task-<name>`.

## 8. Events

Events reach only a connection that subscribed. `terminals` filters
`terminal.output`, `agent.state`, `terminal.gap` and `terminal.resync`.
`model.changed` and `ui.shown` have no terminal, so they reach every
subscriber (`internal/core/api/events_unix.go:51-61`).

| Event | Payload | Sent when | Source |
| --- | --- | --- | --- |
| `terminal.output` | `terminal`, `data` (base64), `seq?` | A terminal printed bytes. `seq` is the offset of the first byte and is omitted when `0`. | `internal/core/api/queue.go:12, 20-32` |
| `agent.state` | `terminal`, `state`, `from`, `at`, `spend_usd?`, `kind?`, `msg?`, `tool?` | An agent in a terminal changed state. A `blocked` state may carry `kind` (`permission`, `question`, `auth`), `msg` and `tool`; a later state carries none. | `internal/core/api/events_unix.go:96-102`, aval `docs/core-protocol.md` (G4) |
| `terminal.exit` | `terminal`, `exit_code` | A terminal's program ended, after its last output. `exit_code` 0 is sent. Not sent when core closes to run the terminal again. | aval `docs/core-protocol.md` (G6) |
| `terminal.gap` | `terminal`, `dropped` | A non-lossless subscriber lost `dropped` output events. | `internal/core/api/queue.go:14, 82-96` |
| `terminal.resync` | `terminal`, `seq?` | A lossless subscriber must reset its emulator. The replay starts at `seq`. | `internal/core/api/queue.go:16`, `internal/core/api/replay_unix.go:72-88` |
| `model.changed` | `change` (a model event) | Core applied a change to the model. | `internal/core/api/queue.go:15`, `internal/core/model/model.go:74-100` |
| `ui.shown` | `ui: {id, kind, rev, payload}` | A panel was shown or shown again. | `internal/core/api/ui.go:5-19` |
| `diff.changed` | `root` | The uncommitted changes of the repository at `root` (as Git prints it, `/private/var/...` on macOS) changed; at most one a second per root; only to a connection that called `review.watch`. | `internal/core/api/watch_unix.go` (aval#412, G7) |

`agent.state` values are `working`, `blocked`, `done`, `idle`, `error`. The
`clear` report removes the agent
(`internal/term/pty/osc.go:90-100`, `internal/core/agentstate/agentstate.go:55-60`).
A terminal reports its state with the OSC 7501 escape sequence. Only the
`state=` key is read, so a `blocked` event does not say what is blocked (gap
G4). Core answers the capability query `ESC ] 7501 ; ?` itself
(`internal/term/pty/osc.go:119`). The emulator must not answer it too.

The model event, in `change` (`internal/core/model/model.go:74-100`):

- Fields: `op`, `workspace?`, `tab?`, `pane?`, `target?`, `name?`, `dir?`,
  `delta?`, `terminal?`, `state?`, `code?`, `tail?`.
- `op` is one of `workspace`, `tab`, `split`, `close`, `move`, `resize`,
  `state`.
- A `tab` op carries the new terminal: `{id, cwd, command, size, state,
  no_restart?, parent_id?}`. Its `state` is empty and it has no `tail`.
  observed.
- A `state` op carries `pane` and `state`. The first one is `alive`. The one
  on exit carries `code` and `tail` (up to 16 KiB, base64).
  observed: `{"op":"state","pane":"t3.pane","state":"exited","code":137,
  "tail":"..."}`.
- Before G1, published model events never carry `seq`; with G1 they do. The store sets it on a copy
  (`internal/core/model/store.go:141-143`,
  `internal/core/api/terminals_unix.go:38-42`).
- `size` is always `0x0`. Nothing sets it
  (`internal/core/model/model.go:38-48`).

There is no event for a terminal that exited. The `state` op with
`state:"exited"`, `code` and `tail` in `model.changed` is enough: it carries
the pane, the code and the output, and `ls` is the fallback. That is the
position of gap G6.

## 9. Terminal stream

Use `subscribe` with `replay:true`. That makes the stream lossless.

- **Replay.** For each terminal that exists at `subscribe` time, core queues
  a replay marker. When the writer reaches the marker it sends the last
  `DefaultReplayMax = 256 KiB` of that terminal as `terminal.output` events
  of at most 32 KiB, with real `seq` values
  (`internal/core/api/replay_unix.go:13-35, 53-66`,
  `internal/core/api/events_unix.go:36-41, 66-88`). A terminal that is only
  in the model, with no stream in this core process, replays its saved tail
  (up to 16 KiB) counted from `0`. observed. `docs/core-protocol.md:206` says
  that an exited terminal replays only its tail. The code is more exact: an
  exited terminal that ran in this process still has its stream.
- **A terminal made after `subscribe`.** It gets no marker. Its output
  arrives live, starting at `seq` `0`. Learn about it from `model.changed`.
- **Seq contract.** `seq` is the byte offset of the first byte of
  `terminal.output` in that terminal's stream. A stream that continues has
  `seq` equal to the previous `seq` plus the length of its decoded `data`.
  Output already covered by the replay is skipped, so a duplicate never
  arrives (`internal/core/api/events_unix.go:79`).
- **Gap.** Without `replay`, a slow subscriber loses output. Core turns the
  oldest queued output into `terminal.gap` with `dropped` and merges
  neighbours (`internal/core/api/queue.go:82-96`). The desktop always
  subscribes with `replay`, so it does not get gaps. If one arrives, treat it
  like a resync.
- **Resync.** With `replay`, a dropped output becomes `terminal.resync`
  instead. On it, reset the emulator for that terminal and expect the replay
  to follow from `seq`. The wire form carries `terminal` and `seq` only
  (`internal/core/api/replay_unix.go:72-88`).
- **Backpressure.** Each subscriber has a queue of 256 events
  (`internal/core/api/queue.go:46`). A full queue drops the oldest output.
  A queue that is full of events that cannot be dropped, such as
  `model.changed`, closes the connection. Read the socket in its own task and
  never block it on rendering.
- **Partial first escape sequence.** Replay starts at an arbitrary byte, so
  it can begin in the middle of an escape sequence or a multi-byte
  character. The emulator must start from a clean state at the first
  `terminal.output` after `subscribe` and after each `terminal.resync`, and
  must ignore the broken lead-in. observed (spike #3, 2026-12-10): core
  replays the last 256 KiB cut by byte count
  (`internal/core/api/replay_unix.go:53-66`); a terminal that printed 810 000
  bytes replayed from seq 547856, between `\r` and `\n`. The spike drops bytes
  up to the first newline or escape when the first output has `seq > 0`.
- **Late terminals.** A terminal that exits keeps its stream and replay for
  as long as core runs. After a restart it replays the saved tail only.
- **Size.** Core sets the pty size from `run` (`cols`, `rows`) and `resize`
  (G2, aval#410); without them it keeps the system size (observed before G2:
  `stty size` printed `0 0` on macOS). Core does not store the size, so the
  desktop sends `resize` for each pane on every size change (at most once per
  frame), after it reconnects, and after a terminal goes `restoring` to
  `alive`. Checked against aval main: `run` at 100 by 30 then `stty size`
  prints `30 100`; `resize` to 90 by 25 prints `25 90`
  (`crates/protocol/tests/core.rs`, which skips on a core without `resize`).

## 10. Startup and reconnect recipe

Run these steps in order. Any failure from step 2 on goes to the reconnect
backoff below.

1. Connect to the socket (section 2). If that fails, run the start recipe
   (section 3) once, then connect.
2. Send `hello` `{"version":1}`. On `version`, stop and show the update
   state. On `peer`, stop.
3. On the subscribed connection, send `subscribe` with `{"replay":true}`. Do
   it before `ls`, so a terminal made between the two calls arrives in the
   stream.
4. Start reading events and queue them. Do not render the terminals yet.
5. On the requests connection, send `ls`. Build the terminal list from it.
   For each terminal, wait for its replay output.
6. Send `agents`. Fill the agent states and the order.
7. Send `task.ls` for each repository the desktop shows.
8. Send `focus` with the current window state.
9. Apply the queued events and go on with the live stream.
10. After the link is ready, send `usage` on its own connection, off the UI
    thread, and fill the spend bars when it answers. It is not part of the
    recipe: core v0.6.0 took 14.3 s to answer it on an M4 (#33). Repeat it
    when the usage board is open, not on a timer faster than 30 s.

A core before G1 has no `model` method: it answers `bad_request`. The
desktop then builds the layout from `ls` and from the `model.changed` events
it sees, so after a reconnect the layout can drift; it keeps the last known
layout and marks it stale.

A core with G1 (aval#409, PRs 426, 428 and 430) answers `model` with
`{seq, workspaces}`: the desktop calls it right after `subscribe`, drops each
`model.changed` whose `change.seq` is not above the snapshot's, and calls
`model` again when a `change.seq` is more than one above the last it applied.
A `split`, `close`, `move` or `resize` change also makes it call `model` again:
core owns the layout, the desktop never works it out. The layout is a leaf
`{pane}` or a split `{dir, ratio, a, b}` with `ratio` in thousandths for `a`.
`pane.split`, `pane.close`, `pane.move`, `pane.resize`, `workspace.new`,
`workspace.rename`, `tab.new` and `tab.rename` change it; no call closes a
workspace or a tab.

**Reconnect backoff.** On a lost connection wait 1 s, then 2 s, 4 s and
8 s, doubling each time up to a cap of 30 s. Stay at 30 s until it works.
Reset to 1 s after a successful `hello`. These numbers are desktop choices.
During the wait, run the start recipe again if the socket is gone, because
core may have been stopped. After a reconnect run steps 2 to 10
again. The emulator state of every terminal is reset by its replay.

Show the "aval no responde" state after the first failure that lasts more
than the 5 s poll.

## 11. Data outside the protocol

| Data | How the desktop gets it today | Under `docs/contract.md`? |
| --- | --- | --- |
| Notes | Read `<repo root>/.aval/notes.md`. Lines match `- [YYYY-MM-DD] kind: text (evidence: path)` (`internal/agent/notes/notes.go:26`). At most 25 entries, 2048 bytes and 60 days (`internal/agent/notes/notes.go:15-18`). Write with `aval notes` (`cmd/aval/notes.go:19`). | No. `docs/cli.md:286-292` has no `--json`. |
| Memory | Run `aval memory search WORDS [--type T] [--limit N] [--project P] [--store sqlite\|engram]`. Text only: `#<id> [<type>] <title> (<project>)` then the content (`cmd/aval/memory.go:17, 112-123`). `aval memory export` writes JSON lines with the header `{"aval_memory":1}` (`internal/agent/memory/jsonl.go:14-30`). The sqlite store is `<state>/aval/memory/memory.db` (`cmd/aval/memory.go:84-96`). | No. `docs/cli.md:310-316`. |
| Guard | Read `guard.policy` and `guard.allow` in `~/.config/aval/private/` (`$AVAL_PRIVATE_DIR` overrides) (`internal/agent/guard/hook.go:26-31`). `aval guard list` prints text (`cmd/aval/guard_cmd.go:150-196`). Writes need a terminal, so the desktop runs them in a PTY (`cmd/aval/guard_cmd.go:57-76`). Default level is `deny`, and `secrets-push` and `secrets-prod` are `ask` (`internal/agent/guard/policy.go:29-34`). | No. `docs/cli.md:278-284`. |
| Secrets | Run `aval secrets list` for names, one per line (`cmd/aval/secrets.go:131-139`). The project manifest `.aval/secrets.manifest` has `VAR=NAME` lines and `# pending: <why>` marks (`internal/core/secrets/manifest.go:35-95`). `aval secrets log` prints the usage log from `secrets.log`, JSON lines, in the private folder (`docs/guide.md:470-478`). The desktop never reads a value. | No. `docs/cli.md:376-382`. |
| Backups | Read `~/.aval-backup/<YYYYmmdd-HHMMSS>[-n]/manifest.json` (`internal/core/backup/backup.go:1-8`). `aval restore --list`, `latest`, `<id>`, `--pin`, `--unpin` print text (`cmd/aval/core_commands.go:143-160`). `aval generations list --json` is a different store, `~/.aval/generations/` (`docs/contract.md:83-114`). unverified: that the store root is `~/.aval-backup` in every case. | `restore`: no (`docs/cli.md:188-194`). `generations`: yes (`docs/cli.md:201`). |
| Release | Run `aval release status\|next\|patch\|minor\|major\|rc\|beta\|promote\|notes <tag>`. Text only (`cmd/aval/release.go:15-30`). A cut runs the tests of the repository. | No. `docs/cli.md:334-340`. |
| Decks | Run `aval deck build\|check\|example`. A build writes the PDF and keeps `<name>.deck.json` beside it (`cmd/aval/deck.go:18-19, 128-139`). There is no list command: scan for `*.deck.json` and `*.pdf`. | No. `docs/cli.md:318-324`. |
| Relay | Run `aval relay status\|log\|doctor` with `--json` (`cmd/aval/relay.go:98-106`). `status` keys: `enabled, window, runtime, tier, source, err_pct, repo, paused, state_dir, relays, last` (`cmd/aval/relay_status.go:21-32`). It depends on the working directory (`relayRoot()`). unverified: the keys of `doctor --json`. | No. `docs/cli.md:362-366` does not show the flag. |
| Task runs | Read `<state>/aval/runs/<id>.json`: `{id, file, item, path, branch, terminal, state, started}`. `state` is `preparing`, `running`, `waiting`, `blocked`, `done` or `stopped` (`internal/core/run/store.go:19-47`, `cmd/aval/run_task.go:21-60`). `aval run --list` prints a tab table. A plan item matches `^- \[([ xX])\] (?:\*\*)?(T\d+)\b\s*(.*)$` (`internal/core/run/task.go:20-47`). | No. `docs/cli.md:270-276`. |
| Config, theme, motion, language | Read `${XDG_CONFIG_HOME:-~/.config}/aval/config`, lines of `key = value` (`internal/core/config/config.go:120-122`, `docs/contract.md:15-18`). Keys: `repo, theme, background, glyphs, motion, update_check, language`, `usage.billing`, `usage.budget.<consumer>.<window>` (`internal/core/config/config.go:38`, `docs/contract.md:22-27`). Use `aval config get\|set\|list\|path` (`docs/cli.md:64-70`). Precedence is flag, environment, file, default (`docs/guide.md:869`). `language` is `auto`, `en` or `es` (`internal/core/config/config.go:56`). There is no `aval theme` command. | Yes. |
| `notify.toml` | The file `notify.toml` next to `config`, read once at `aval ctl serve` start (`cmd/aval/core_notify_unix.go:117-127`). Tables: `[sound]` with `enabled`, `blocked`, `done`, and `[dnd]` with `start`, `end` (`config/aval/notify.toml`). Changing it needs a core restart. | No. `docs/core-protocol.md` documents it, and the protocol is not part of the contract. |
| Usage, 5 hours | Run `aval usage --window 5h --json` (`cmd/aval/usage.go:19-27, 55-71`). Keys: `billing, by, window, rows[], total, block_5h, week_7d, checks[], over, files, corrupt_lines` (`internal/agent/usage/render.go:183-290`). `block_5h` is `{active, start, end, remaining_seconds, share_percent}`. `share_percent` is `null` when it does not apply. A row has `key, messages, input, output, cache_write, cache_read, total` and `cost_usd?` under `billing` `api`. observed 2026-12-13 on real data (subscription): `aval usage --window 7d --by day --json` carries `block_5h` too, so one run of about 10 s answers both; `share_percent` was `null` for the block and a number for `week_7d`. unverified: the `api` mode (`cost_usd`). | Yes. `docs/cli.md:111`. |

Rules for the desktop:

- Where the contract says yes, parse the output and tolerate new keys.
- Where it says no, the output can change in any release. Keep each reader in
  one module, with a test that reads a saved sample, and mark it for
  replacement by a protocol method (gaps G8, G9 and G11).
- Run these commands with the `aval` the core was started from, in the
  working directory of the project they describe.

## 12. Known gaps

| Id | Gap | Evidence | Desktop work it blocks | aval issue |
| --- | --- | --- | --- | --- |
| G1 | Closed by aval#409 (`model`, `pane.*`, `tab.*`, `workspace.*`). Was: no method to split, move, resize or close a pane or tab, and no model snapshot. The layout can only be rebuilt from events. | `internal/core/api/server_unix.go:227-254` (no such method), `internal/core/model/model.go:74-82` | Workspace layout, split and close, a correct view after reconnect. | [aval#409](https://github.com/alvaroofernaandez/aval/issues/409) |
| G2 | Closed by aval#410 (`resize`, `run` size). Was: the pty size cannot be set. Core never sets it, and `Session.Resize` has no caller. observed: `stty size` printed `0 0`. | `internal/term/pty/pty_unix.go:20, 39-41`, `internal/term/pty/session.go:81`, `internal/core/model/model.go:38-48` | The terminal view: any full-screen program draws wrong. | [aval#410](https://github.com/alvaroofernaandez/aval/issues/410) |
| G3 | Closed by aval#411 (`run` `restart`). Was: terminals do not restart after a core restart. Every `run` terminal has `no_restart`, so it is restored as `exited`. | `internal/core/model/store.go:194-211`, `internal/core/api/terminals_unix.go:167-185` | Recovery after a crash or an update of core. | [aval#411](https://github.com/alvaroofernaandez/aval/issues/411) |
| G4 | Closed by aval#412: `kind`, `msg` and `tool` on `agent.state` and `agents`. Was: `agent.state` `blocked` has no prompt text and no tool. Only `state=` is parsed from OSC 7501. | `internal/term/pty/osc.go:90-100`, `internal/core/api/events_unix.go:96-102` | The decision queue and the permission card. | [aval#412](https://github.com/alvaroofernaandez/aval/issues/412) |
| G5 | Closed in aval main: `ui.ls` lists the open panels (this client has `UiLs`). Panels still live in memory and are lost when core restarts. | `internal/core/api/server_unix.go:227-254`, `internal/core/api/ui_unix.go:19-110` | Panels shown before the desktop connected, and after its reconnect. | [aval#412](https://github.com/alvaroofernaandez/aval/issues/412) |
| G6 | Closed by aval#412: the `terminal.exit` event. Was: there is no terminal-exit event. The `state` op in `model.changed` carries `code` and `tail`, so it is enough, as long as the desktop reads it from a live subscription. A client that was offline reads `ls` instead. Close the gap only if a standalone event is wanted. | `internal/core/api/terminals_unix.go:303-317` | The exit state of a terminal. | [aval#412](https://github.com/alvaroofernaandez/aval/issues/412) |
| G7 | No event when the diff changes (closed: `review.watch` and `diff.changed`). | `internal/core/api/queue.go:11-17` (no such event) | A live Review view. Watches; polls `review.diff` only against a core without `review.watch`. | [aval#412](https://github.com/alvaroofernaandez/aval/issues/412) |
| G8 | No read methods for the hub: guard, secrets, backups, release, relay. | `internal/core/api/server_unix.go:227-254`, section 11 | The hub boards read text or files. | [aval#415](https://github.com/alvaroofernaandez/aval/issues/415) |
| G9 | No read methods for decks, memory search, plan runs, and 5-hour usage. `usage` covers 7 days. | `internal/core/api/usage_unix.go:9-19`, section 11 | The decks, memory, runs and usage boards. | [aval#416](https://github.com/alvaroofernaandez/aval/issues/416) |
| G10 | `hello` returns only the version, not capabilities. | `internal/core/api/protocol.go:66-68` | Feature checks. The desktop gates on the tag. | [aval#413](https://github.com/alvaroofernaandez/aval/issues/413) |
| G11 | Notification settings are not in the protocol. They come from `notify.toml` at start. | `cmd/aval/core_notify_unix.go:117-127` | A settings screen for sound and quiet hours. | [aval#417](https://github.com/alvaroofernaandez/aval/issues/417) |
| G12 | `aval acp` is a stdio proxy between an editor and one agent. Core hosts only PTYs, and has no method or event for an ACP session. The proxy is not checked against a real editor. | `cmd/aval/acp.go:17-60`, `docs/adr/0017-acp-clients-are-hand-rolled.md:49-52` | The native conversation view. It needs its own ACP client. | [aval#418](https://github.com/alvaroofernaandez/aval/issues/418) |
| G13 | No Windows transport. `aval ctl serve` is unix only. | `cmd/aval/ctl_serve_other.go:12-13` | A Windows build. | [aval#419](https://github.com/alvaroofernaandez/aval/issues/419) |
| G14 | aval ADR 0008 says the protocol is JSON-RPC over stdio, and that core keeps the previous version for one minor release. Neither holds. | `docs/adr/0008-process-boundary-core-memory-desktop.md:29-31, 42-46` | The record of the boundary. | [aval#414](https://github.com/alvaroofernaandez/aval/issues/414) |

## 13. Conformance

`aval ctl conformance --protocol 1 -- <client command>` runs the cases for
that protocol version against the client. Core plays the server. The client
is a small adapter that plays a scripted case and prints what it saw
(`cmd/aval/ctl_conformance.go:13-37`,
`internal/core/api/conformance.go`).

- **Cases.** The JSON files in `internal/core/api/conformance/v1/` (embedded
  at `internal/core/api/conformance.go:27-28, 61-64`). There are 7:
  `error-shape`, `events-in-order`, `handshake-hello-first`,
  `handshake-peer-refused`, `handshake-version-refused`, `request-ids`,
  `usage-na`.
- **Per case.** Core makes a temp directory with the socket `c.sock` and a
  `case.json`, starts the adapter, and stops the case after 15 s
  (`internal/core/api/conformance.go:34, 69, 123-127`).
- **Environment of the adapter.** The environment of the runner plus
  `AVAL_CONFORMANCE_SOCKET`, `AVAL_CONFORMANCE_CASE_FILE` and
  `AVAL_CONFORMANCE_PROTOCOL` (`internal/core/api/conformance.go:98-101`).
- **Adapter contract.** Read the case file. Connect to the socket. Run the
  steps. Print one JSON line per result. Exit 0.
  - `{"connect":"ok"}` or `{"connect":"error","code":"..."}` for the connect.
  - `{"result":...}` or `{"error":{"code":"...","message":"..."}}` for each
    call.
  - `{"event":...}` for each event the case expects.
- **Matching.** The runner compares the adapter's lines to `expect` exactly.
  A server step that waits for a request needs a positive integer `id`.
  A name that starts with `@` binds a value from the adapter, and two names
  must differ. A received request may carry more fields than the case names
  (`internal/core/api/conformance.go:193-195, 236-250, 318-341`).
- **Output.** `ok   <case>` or `FAIL <case>: <reason>` per case. The exit
  status is 1 when any case fails.
- **Scope.** Protocol 1 checks `hello`, `ls`, `subscribe` and the errors
  (`docs/core-protocol.md:283-286`). The other methods have no case, `resize` and the `run`
  params included; `crates/protocol/tests/core.rs` checks them against a real
  `aval ctl serve` and skips on a core older than aval#410 (CI pins v0.6.0).

CI runs this as the `conformance` job of `.github/workflows/rust.yml`, with
`aval` v0.6.0 and the adapter in `crates/protocol/examples/conformance.rs`:

```sh
cargo build -p aval-desktop-protocol --example conformance
aval ctl conformance --protocol 1 -- target/debug/examples/conformance
```

The runner is part of the `aval` binary, so CI must run the binary of the
pinned tag. The pin and the cases then move together.
