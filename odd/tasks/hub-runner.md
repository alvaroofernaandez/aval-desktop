# Hub runner and maintenance dialogs (#46, slices 2 to 4)

Slice 1 (sheet, nav, Resumen, core reads) is merged (#216 to #223). What is
left of #46: the owned-terminal runner every hub write reuses, and the
maintenance dialogs of `design/canvas/ModalsMaintenance.dc.html`.

## Goal

A maintenance dialog runs its `aval` command in a terminal the app owns, shows
the three phases (preview, in progress, result), re-reads Resumen on exit 0 and
shows "Falló" with the output under "Ver detalles" on any other exit. Secret
values never reach core's socket or `desktop.log`.

## Facts read before planning

- The app has no local PTY: every terminal today is core's (`run`/`send`).
  `alacritty_terminal =0.26.0` (ADR 0003) ships `tty::new`, a PTY with a child;
  no new crate is needed.
- CLI output is localized by `LC_ALL`, `LC_MESSAGES`, `LANG`; `LC_ALL=C` gives
  the English text the parsers match.
- `aval init --dry-run` prints one unified diff per file: `--- /dev/null` is a
  new file, `--- a/<path>` one that exists; stderr warns `<path> goes in
  .worktreeinclude but .gitignore does not cover it`.
- `aval update` texts: `Updated X → Y. Undo with: aval update --rollback`,
  `does not match SHA256SUMS`, `attestation did not verify`, `previous version
  was restored`, `uncommitted changes`.
- `aval doctor --json` sample is in `hub.rs` tests already (array of checks).
- HubOverview and ModalsMaintenance have no reference image in `design/out`
  and are not in CI's shoot list.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Runner = `Job {args, mode, cwd, answer}` and one `run(job, on_output) -> Outcome` | one small API for #47 #48 #51 #52 | a trait per page |
| Tty mode uses `alacritty_terminal::tty`, Plain mode `std::process::Command` | the pinned crate already has a PTY | a new PTY crate |
| The runner spawns locally and never imports the protocol | secrets never cross the socket | core `run`/`send` |
| The runner logs args, mode and exit code, never bytes in or out | `logging.rs` rule; a test reads the log | logging output |
| A confirmed `[y/N]` is answered by writing `answer` into the PTY | the dialog's button is the yes | a second prompt |
| `LC_ALL=C` for every run | parsers match English text | parsing Spanish prose |
| Phase rows are static labels, no timings | output has no per-step timing | invented numbers |
| `.env` preview reads names only, values are dropped while parsing | values never shown | keeping the file text |
| Dialogs draw over the sheet, owned by `HubView` | one Esc stack, one focus owner | window dialog host |
| Import, lessons, Dokploy open by a `HubView` method; #47 and #50 add the buttons | their pages are not built | dead buttons |
| No visual case for ModalsMaintenance | no reference in `design/out`; noted on the PR | a fake pass |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-runner-01`: plan, deck, `crates/core/src/hub_run.rs` builders and phases.

- [x] **T1** RED `hub_run::tests` argument builders per dialog; GREEN the builders.
- [x] **T2** RED phase model: preview, running, done (re-read) or failed (output); GREEN `Phase`, `Outcome`.

PR 2 `feat/hub-runner-02`: the parsers in `hub_run.rs`.

- [x] **T3** RED saved-sample parses: doctor JSON, update outcome, init dry-run, env names, terminal text; GREEN parsers.

PR 3 `feat/hub-runner-03`: `crates/app/src/features/hub/runner.rs`.

- [x] **T4** RED Plain captures stdout and exit code; Tty runs in a PTY and takes the answer.
- [x] **T5** RED a secret written to a Tty run is in neither its output nor the captured log.

PR 4 `feat/hub-runner-04`: dialog frame in `maintenance.rs` and the Reparar phases.

- [x] **T6** RED host case: Reparar runs `doctor --fix`; exit 0 re-reads the doctor, exit 1 shows Falló and the output.

PR 5 `feat/hub-runner-05`: Arreglar N on the Doctor card, the Reparar rows, steps and Ver detalles (rendering on the PR 4 model; no new test).

PR 6 `feat/hub-runner-06`: Actualizar from the Versión card, its result variants and «Volver a».

- [x] **T7** RED host case: Actualizar runs `update --channel` and re-reads Versión and Salud; Volver a runs `--rollback`.

PR 7 `feat/hub-runner-07`: Preparar and Aplicar ajustes.

- [x] **T8** RED host cases: the init preview then `init` with the answer; `sync`.

PR 8 `feat/hub-runner-08`: Pasar un .env, Aplicar lecciones, Dokploy (opened by a `HubView` method). `Closes #46`.

- [x] **T9** RED host cases per dialog: the args they run and the re-read.

Gates per push: fmt, clippy `-D warnings`, `cargo test --workspace`, `scripts/check-docs.sh`.

## Left out

- Deshacer (`aval restore latest`) after Reparar, and the per-step timings.
- Actualizar's Novedades list: no CLI or core read gives the release notes.
- Aplicar lecciones' proposals, Descartar and Decidir luego: they need `insights --propose` from the #51 page.
- The focus on Cancelar for Dokploy and on Cerrar for the dirty tree.
- The ModalsMaintenance visual case: `design/out` has no reference for it.
