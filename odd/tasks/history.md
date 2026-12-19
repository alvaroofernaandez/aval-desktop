# History picker (#41)

Past conversations: search, resume, rename, delete. ⌘⇧O opens it.

## Facts read before planning

- `aval history` needs at least one query word (no list-all), prints a JSON array
  `[{id, project, cwd, last, excerpt, resume, score}]`, exits 1 with "no session matches"
  when empty. It has no turn count, no title, and indexes Claude Code only.
- `aval history delete` does not exist (read in aval `cmd/aval/history.go`): deleting a Claude
  Code row keeps only a tombstone in the desktop store.
- The state path rule is `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/` (docs/build.md), so the
  file is `.../aval/desktop/history.json`, not the `aval-desktop/` folder the issue wrote.
- The aval search ranks per word: exact 5, prefix 4, inside 3, one typo 2, subsequence 1, and
  +2 when the word is in the first prompt; every word must match; best score then newest.
- ACP: `AcpClient::load_session` exists (hypothesis.rs); `loadSession` capability is parsed.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Claude Code rows come from `aval history <query>`; without a query only the desktop's own rows list | the CLI cannot list all | A made-up broad query |
| Search matches the title and the first user prompt, never answers | the board says "Solo se buscan tus mensajes" | Searching answers |
| Time labels reuse `format_relative` / `format_date`; "ayer, HH:MM" is new | one formatter for dates | A second one |

## Tasks (one PR each, under 400 lines)

- [ ] **T1** core `history.rs` + `history.*` i18n. RED first: `history::search_ranks_fuzzy_matches`.
- [ ] **T2** protocol reader for `aval history --json` + sample fixture; desktop record store.
- [ ] **T3** picker view, `history.open` (cmd-shift-o), rename, delete modal, resume, tab focus.
- [ ] **T4** visual cases (History dark/light), limits, numbers in docs/build.md.

## Out of scope

- `history.search` in core; other agents' history; export.
