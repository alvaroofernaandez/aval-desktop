# Hub: Copias de seguridad, Restaurar and Entornos de prueba (#48)

The page `hub.open_backups`: the backups core lists, Restaurar with a confirm
that names what it overwrites, and the sandboxes of `aval dev`. Built on the
hub runner of #46 (`hub_run`, `runner.rs`, the dialog frame in `maintenance.rs`).

## Goal

A person opens Copias de seguridad, sees each backup with its plain origin, when,
how many files and how big, restores one after a confirm whose safe button is
focused, and resets or removes a test environment.

## Facts read before planning

- aval main serves `backups.ls` and `dev.ls` (aval `docs/core-protocol.md`).
  `backups.ls` -> `[{id, time, entries, pinned, failed, pending, legacy, reason?,
  origin?, size?, paths?}]`, newest first; `time` is RFC 3339; a `legacy` run has
  no `size` and no `paths`. `dev.ls` -> `[{name, root, ready}]` by name.
- `aval restore <id>` prints one `<action>  <path>` line per step then
  `restored <id>`; it never asks `[y/N]`. `aval restore --dry-run <id>` writes nothing.
- `aval dev reset --name N` removes the sandbox and prepares it again (it needs
  the repo: it runs in the space's folder). `aval dev rm --name N` removes it.
  `aval dev ls` prints `<name> <ready|incomplete> <root>`, or
  `no dev sandboxes (aval dev creates one)`.
- `origin` is the command that made the run: `doctor --fix`, `sync`, `update`,
  `secrets import`, `uninstall` (issue copy).
- The hub's `Reads` is built by `{version, doctor, update, hooks, started}`; #47
  adds its own. This page keeps its reads apart (`BackupReads`) so the two do not
  collide.
- Core has no write method for restore or dev: both are CLI writes run in the
  runner's Tty mode.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Reads in their own `BackupReads {backups, sandboxes}` | #47 grows `Reads` in parallel | two more fields on `Reads` |
| `sandboxes` uses `dev.ls`; a core without it falls back to `aval dev ls` (Plain) | the issue asks for the fallback | failing the section |
| Origin is an i18n key; an unknown origin shows its raw word | a newer aval adds origins | hiding the origin |
| Core owns row model, size text, ago text, arg builders, `dev ls` parser | logic in `crates/core`, UI in `crates/app` | formatting in the view |
| `--name=N` for dev writes | a name that starts with `-` stays a value | `--name N` |
| Restore, reset and remove are Tty jobs; Cancelar is focused when they open | destructive; the safe button wins Enter | Enter confirms |
| Restore dialog lists `paths` of the row; a legacy row says it cannot list them | `backups.ls` carries no manifest detail for it | inventing a count |
| After exit 0 re-read `backups.ls` (restore, a new run is saved) or `dev.ls` | the page must show the truth | patching the list |
| Result of Restaurar names the `.displaced` folder | the board draws it; nothing is lost silently | a bare "Terminado" |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-backups-01`: this plan, the deck, protocol `backups.ls` and `dev.ls`.

- [x] **T1** RED `crates/protocol/tests/hub.rs`: a saved `backups.ls` and `dev.ls` sample parse (legacy row without size); an older core answers `bad_request`. GREEN `BackupsLs`, `DevLs`.

PR 2 `feat/hub-backups-02`: `crates/core/src/hub_backups.rs`.

- [x] **T2** RED `origin_maps_to_plain_spanish`; GREEN `origin_key`.
- [x] **T3** RED row model: newest is "la última", warn chip for failed or pending, hide size and paths for a legacy row, size and "hace N" text; GREEN `Row`, `rows`, `size_text`.
- [x] **T4** RED `aval dev ls` saved sample, empty case, a root with a space; GREEN `parse_dev_ls`.
- [x] **T5** RED argument builders `restore`, `dev_reset`, `dev_rm`; GREEN builders.

PR 3 `feat/hub-backups-03`: the page and its states (`crates/app/src/features/hub/backups.rs`), nav row on.

- [ ] **T6** RED host cases: the list with the newest marked; empty, error with Reintentar; sandboxes empty; a core without `dev.ls` falls back to `aval dev ls`. GREEN page.

PR 4 `feat/hub-backups-04`: Restaurar.

- [ ] **T7** RED host cases: the dialog opens with Cancelar focused and Enter cancels without running; Restaurar runs `restore <id>` and re-reads `backups.ls`; a failure shows Falló. GREEN dialog.

PR 5 `feat/hub-backups-05`: Reiniciar and Eliminar.

- [ ] **T8** RED host cases: each confirms with Cancelar focused, runs its args in the space folder, re-reads `dev.ls`. GREEN dialogs.

Gates per push: fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast`, `scripts/check-docs.sh`.

## Left out

- Pinning and unpinning (`aval restore --pin`): the board draws no control for it.
- Created date and size of a sandbox: dropped by aval#465.
- The visual check of HubBackups: the board is not in CI's shoot list and the app has no pixel harness for the hub; noted on the PR, not faked.
- Creating a backup by hand and `aval generations` (out of scope in the issue).
