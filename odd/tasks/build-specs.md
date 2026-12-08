# Plan: build specs (issues and milestones an agent can build from)

Owner request (2026-12-08): "deja las issues y todo en milestone en base al
plan, a aval core, y al artifact para que las specs sean perfectas para que la
construcción de código de todo aval desktop sea prácticamente sin toma de
decisiones, dudas ni preguntar nada porque esté todo en las specs".

## Goal

Every piece of aval desktop has one GitHub issue in a milestone. Each issue
names its boards, the core methods it calls, its files and its tests, so an
agent builds it without asking. Every decision is taken now, and every core
gap has an aval issue.

## Inputs (read-only research, 2026-12-08)

- aval core at `main` `17bd20da` (tag v0.6.0): `docs/core-protocol.md` and
  `internal/core/api`. It has 22 methods and 6 events on a unix socket, with
  JSON lines, protocol version `1`.
- The design in `design/`: 66 boards in 11 flows. 36 boards map to an issue
  and 30 to none.
- The issues: #3 to #27 and the milestones `v0.5.0 · aval desktop MVP` and
  `Later`. #11 to #26 have only Goal and Acceptance criteria.

## Findings that change what is written

1. **The transport in ADR 0001 is wrong.** Core serves a unix socket with JSON
   lines, not JSON-RPC 2.0 over stdio (`internal/core/api/protocol.go:113-119`,
   `docs/core-protocol.md:9`). ADR 0001 followed aval ADR 0008 instead of the
   code. #4 already requires that closing the window never stops the daemon,
   and only the socket allows that.
2. **Core lacks what the MVP window needs.** There is no PTY resize, no pane
   split, close, move or resize, no model snapshot, and no tab or workspace
   rename or close. The model has these ops (`internal/core/model/model.go:74-82`),
   but no method exposes them, and no aval issue covers them.
3. **After a core restart, terminals come back `exited`.** Only the layout and a
   16 KiB tail survive, while #4 promises that they are restored.
4. **Many features exist only in the CLI:** notes, memory search (with no
   JSON), guard, secrets, backups, release, decks, the 5h usage window and
   `odd/tasks` runs. `agent.state=blocked` carries no prompt text. There is no
   `ui.ls`, no terminal-exit event and no diff-changed event.
5. **30 boards have no issue:** the native conversation, the composer, the
   history, the chips, the attachments, the image and design previews, the
   dialogs, the app lifecycle, the brand assets and every hub page.
6. **No issue owns the shared base:** the Rust workspace, the CI job, the
   protocol crate, the settings store, i18n plumbing, logging, packaging, the
   benchmark harness and the visual check against the boards.
7. **The labels have problems.** `type:feat` and `type:feature` are
   duplicates, and so are `type:bug` and `type:fix`. `priority:*`, `feature`,
   `enhancement`, `spike`, `research` and `roadmap` sit outside the four axes.

## Decisions

The owner confirms the rows marked **owner**. The rest follow from the
evidence given.

| # | Decision | Evidence |
| --- | --- | --- |
| D1 | Transport is core's unix socket with JSON lines and protocol `1`. ADR 0002 supersedes that line of ADR 0001. | Finding 1 |
| D2 | Daemon lifecycle: connect to the socket. If it is absent, spawn `aval ctl serve` detached (`setsid`) and poll the socket. Never stop it on quit. | `docs/core-protocol.md`; #4 |
| D3 | The minimum core is tag v0.6.0, protocol `1`. CI runs `aval ctl conformance --protocol 1` against the protocol crate. | Research §6 |
| D4 | **owner** Every board belongs to an issue, in four milestones: `v0.5.0 · aval desktop MVP` (retire Herdr), `Native conversation`, `aval hub` and `Later`. | Finding 5 |
| D5 | **owner** The hub and other screens read data through new core read methods (aval issues). Human-only writes (guard level, secrets, release) run the aval CLI in an app-owned PTY, as the CoreMap board proposes (P3). | CoreMap board; ADR 0008 boundary |
| D6 | **owner** The light hover is `#f2f2f2`. The selected state is `#e6e6e6`, so with that value hover and selected would look the same. The 28 boards are aligned, in the repo and in the live canvas. | `design/tokens.json` drift |
| D7 | `warnBg` follows `tokens.json` (`.12` dark, `.10` light), and SubagentStates is aligned to it. | tokens drift |
| D8 | UI copy is the Spanish on the boards. Where a board and a SPEC disagree, the board wins. An i18n catalog ships from the first screen with Spanish as the default, and #22 adds English. | `design/copy.md`; canvas |
| D9 | Spike #3 picks the terminal library and the gpui-kit pin by the criteria written in #3. It records the choice in ADR 0003, with `alacritty_terminal` as the default candidate. | ADR 0001 |
| D10 | Platforms: macOS ships (bundle, signing and notarisation in their own issue). Linux builds in CI. Windows waits for a core transport (aval issue). | Core is unix-only |
| D11 | The git panel runs `git` itself, because the logic lives in git, not in aval. Decks are listed by a core method and opened in the system PDF viewer. UI mode is a desktop setting. | #12, #17, #19 open questions |
| D12 | Undrawn sections (Settings › Teclado and Conexión, empty and error states) are specified in the issue from existing components and copy rules, with no new board. | Design inventory §4 |
| D13 | Labels: only the four axes. Duplicates and off-axis labels are removed from the issues, and `type:feature` and `type:bug` are deleted. | aval-pr skill |

## Tasks (branch `docs/build-specs` from `main`, one commit each)

1. **ADR 0002, the transport.** Write `docs/adr/0002-core-over-its-unix-socket.md`
   (D1, D2, D3). Mark the transport line of ADR 0001 as superseded, then fix
   `README.md`, `docs/adr/README.md` and `design/README.md` where they say
   stdio. Check: `scripts/check-docs.sh` exits 0.
   Commit `docs(adr): 0002 talk to core over its unix socket`.
2. **The core contract.** Write `docs/core-contract.md`: the pinned contract the
   desktop builds against, covering transport, lifecycle, every method and
   event with its payload, the failure cases and the known gaps with their
   aval issue. Every line is verified against aval v0.6.0 with a file:line.
   Commit `docs(core): pin the core contract the desktop builds against`.
3. **Build conventions.** Write `docs/build.md`: crate layout and feature
   folders (ADR 0001), naming, the settings file (path, format, keys, defaults),
   i18n catalog, logging and log location, error mapping from core error
   codes, test commands, the CI job, the benchmark harness and the visual check
   against `design/out/`. Each library or API named is checked in its docs.
   Commit `docs(build): conventions every issue builds on`.
4. **Token drift (D6, D7).** Update `design/tokens.json` and the drifting
   boards in `design/canvas/`, then republish the live canvas so both match.
   Check: `node --test design/tools/` passes with an empty drift list.
   Commit `fix(design): settle the light hover and warn background`.
5. **aval core issues.** In alvaroofernaandez/aval, open one issue per gap in
   Findings 2 to 4 and D5, D10:
   - pane and layout methods with a model snapshot and PTY resize;
   - restart of persisted terminals;
   - blocked prompt text, `ui.ls`, and terminal-exit and diff-changed events;
   - read methods for the hub (P2) and for decks, memory search, plan runs and
     the 5h usage window;
   - `hello` capabilities;
   - notification settings over the protocol;
   - `aval acp` for the native conversation;
   - a Windows transport;
   - an amendment to ADR 0008 (stdio to socket).

   Each issue follows the aval-pr template, after a duplicate search.
6. **Labels and milestones (D4, D13).** Create the missing milestones with
   descriptions, remove the duplicate and off-axis labels, and give every
   issue exactly one `type:`, `area:`, `size:` and `status:`.
7. **Desktop issues.** Rewrite #3 to #26 and create the new ones: workspace
   and CI, protocol crate, settings and i18n base, app lifecycle, dialogs,
   brand and fonts, packaging, benchmark harness, visual check, conversation,
   composer, history, chips, attachments, image preview, design preview, and
   the hub shell and pages. Every body uses the template and names:
   - its boards and scenes;
   - the exact copy source;
   - the tokens;
   - the core methods and events from `docs/core-contract.md`;
   - its files under `crates/`;
   - tests with commands;
   - its blockers (desktop and aval issues);
   - its out of scope.

   Sub-agents draft the bodies in the scratchpad. Each draft is reviewed
   against the template and the research before `gh issue edit`/`create`.
8. **Scope index.** Rewrite #27 as the index: milestones, the build order and
   the dependency graph (one Mermaid block), the decisions table and the core
   prerequisites.
9. **Verify.** A script checks every open issue for the six sections, the four
   labels, a milestone, and blockers that exist. It also checks that each of
   the 66 boards is named by at least one issue. Pass means 0 failures.
10. **Close.** Add the result to this plan and push the branch. Open a PR for
    tasks 1 to 4. Update the `aval notes add next` note and Engram.

## Risks

- The new core methods change aval. Its issues are specs only; building them
  is aval's work, and the desktop issues that need them stay `status:blocked`.
- The number of issues (about 45) makes the drafts long. The coverage script
  in task 9 is the guard against a missed board or section.
- D6 republishes the live canvas artifact. Tasks 4 and 7 are the only writes
  outside GitHub issues and this repo.

## Out of scope

- App code, and building the core methods in aval.
- New boards (D12 specifies undrawn states in the issues instead).

## Result (2026-12-08)

- Tasks 1 to 4: commits ae47ce1 (ADR 0002), 2f50e4a (core contract),
  d788495 (build conventions) and d374c84 (light hover and warnBg).
- Task 5: aval issues alvaroofernaandez/aval#409 to #419, one per gap.
- Task 6: milestones `v0.5.0 · aval desktop MVP`, `Native conversation`,
  `aval hub` and `Later`; every issue has one `type:`, `area:`, `size:` and
  `status:` label.
- Task 7: #3 to #26 rewritten, #30 to #52 created. 48 open issues: 17 MVP,
  9 Native conversation, 9 aval hub, 12 Later, plus the index. #3 is the only
  `status:ready` spec.
- Task 8: #27 is the index, with the build order, one Mermaid graph, the
  decisions and the core prerequisites.
- Task 9: `python3 -I scripts/check-issues.py .` prints
  `0 failures; 66/66 boards named; 48 open issues`.

Owner questions the bodies leave as `hypothesis:`:

- #37: the quit modal reads "se detiene todo esto" on the AppLife board, but
  quitting never stops core. The body proposes "Seguirán en marcha en aval.
  Vuelve a abrir la app para verlos."
- #31: "aval no responde" has no string on the CoreStates board.
- #32: the Settings board draws "Idioma de la app" and the water switch on;
  the defaults stay `system` and off.
- #41: the history index lives in the desktop, since core has no history read.
- #13 and #18 follow their boards: GitHub-style Kanban columns, and native
  Mermaid with no download.
- Empty and error copy the boards do not draw was written for D12; check it
  against `design/copy.md`.
- Board errors found while drafting: ModalsDestructive says `aval sandbox`
  (the CLI is `aval dev`); ReleaseFlow shows `cargo test --workspace` (the
  aval release gate runs `go test ./...`).
