# Hub: Notes y lecciones page (#50)

Builds on the runner and Insights dialog of #46 (`hub_run`, `features/hub/runner.rs`,
`Kind::Lessons`). Core side: `notes.ls` and `lessons.ls` (G8, aval#415, closed).

## Goal

The Notes y lecciones page lists the project's notes by kind and the lessons, adds a note
through the CLI, tests a lesson against a typed command and opens the Insights dialog.

## Facts read before planning

- `notes.ls {cwd}` -> `[{date, kind, text, evidence?}]`, oldest first; `date` is `YYYY-MM-DD`,
  `kind` is `next`, `gotcha` or `decision`. `lessons.ls` -> `[{name, paths, commands, body}]`.
- Limits (aval `internal/agent/notes`): 25 notes, 2048 bytes of the file, 60 days. The file
  is one line per note, `- [date] kind: text (evidence: path)`, so the byte count is derivable
  from `notes.ls`. The CLI prunes the oldest on a write; it does not refuse a long note.
- `aval notes add next|gotcha|decision TEXT [--evidence PATH]` runs in the repo; it refuses a
  credential-looking text (exit 1, nothing written).
- `aval lesson test NAME --payload FILE` takes a PreToolUse payload FILE, not a command. It
  prints `fires  TARGET` or `quiet  TARGET`, and exits non-zero for one payload (it wants one
  firing and one quiet), so the verdict is read from stdout, not from the exit code.
- `aval insights --propose` prints `proposed N lesson(s) in PATH`; that N is the count of
  "N lecciones propuestas" (the issue's hypothesis, settled by the CLI text).
- Lesson body limit is 1200 characters.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `hub_notes.rs` holds kinds, grouping, limits, the secret check, args and verdict parsing | pure, tested without a window | logic in the view |
| Own reads in `notes.rs`-side `Reads` fields | same pattern as guard and secrets | a second client |
| The verdict is parsed from stdout | the exit code is non-zero for one payload | trusting exit 0 |
| The typed command goes in a temp payload file | the CLI has no command flag | a core change |
| Secret check before the CLI, CLI error shown as is | acceptance: the CLI is the truth | only one of them |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-notes-01`: plan, deck, `NotesLs` and `LessonsLs` in the protocol.

- [x] **T1** RED protocol decodes saved `notes.ls` and `lessons.ls` samples; GREEN the types.

PR 2 `feat/hub-notes-02`: `crates/core/src/hub_notes.rs`.

- [x] **T2** RED `kind_maps_to_spanish_label`; GREEN `Kind`.
- [x] **T3** RED secret-looking text is rejected; GREEN `looks_secret`.
- [x] **T4** RED grouping newest first and limits; GREEN `Notes::new`, `Limits`.
- [ ] **T5** RED `add_args`, test payload and verdict parsing, proposed count; GREEN builders.

PR 3 `feat/hub-notes-03`: the page with the notes, limits, empty and error states.

- [x] **T6** RED host case: notes show by kind from `notes.ls`; error shows Reintentar.

PR 4 `feat/hub-notes-04`: add form, lessons list, test action, Revisar.

- [ ] **T7** RED host case: Añadir runs `notes add` and re-reads on exit 0; a secret runs nothing.
- [ ] **T8** RED host case: lessons list; the test shows the CLI verdict; Revisar opens Insights.

Gates per push: fmt, clippy `-D warnings`, `cargo test --workspace`, `scripts/check-docs.sh`,
`node design/tools/shoot.mjs HubNotes`.

## Left out

- The draft lesson card ("Lección nueva", borrador): `aval lesson add` is not in the issue's
  behaviour.
- Editing or deleting a note (the CLI has `add` only).
