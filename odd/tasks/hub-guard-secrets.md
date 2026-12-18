# Hub: Guard, Secretos and destructive dialogs (#47)

Builds on the runner of #46 (`hub_run`, `features/hub/runner.rs`, the dialog frame in
`maintenance.rs`). Core side: `guard.levels` and `secrets.ls` (G8, aval#465, #466, #467).

## Goal

The Guard and Secretos pages read core, every write runs the `aval` CLI in the
owned terminal, and each destructive action asks first with the safe button
focused. A secret value never reaches the UI, a log or the socket.

## Facts read before planning

- `guard.levels {cwd?}` -> `{rules:[{rule, level, layer}], preset?, protected?:[{glob, layer}],
  allowed?:[cmd], last?:{time, command, rule, exact}}`. `layer` is `built-in`, `global`
  or `project`; every optional field is absent when empty (aval `docs/core-protocol.md`).
- `secrets.ls {cwd?}` -> `{names, entries?:[{name, var, env?, state, reason?}]}`; `state`
  is pending, stored or missing; no `entries` without a manifest.
- `task.rm {cwd, name}` -> `{branch_kept}`; errors `dirty`, `has_children`.
- CLI writes: the guard `level RULE deny|ask|allow` subcommand, `aval secrets set|gen|rm NAME`,
  `aval dev reset|rm --name N`, `aval uninstall --yes`, `aval restore ID`.
- ModalsDestructive: `Cancelar` is the safe button of each dialog and is focused. The
  board's footnote says `aval sandbox`; the CLI is `aval dev` (reported on the PR).
- Floor rules never go looser than their built-in level: the board disables every level
  above it (`secret-read`, `env-dump`, `guard-write` deny; `secrets-push`, `secrets-prod` ask).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `hub_guard.rs` holds the rule table, floor and loosen/tighten classification | pure, tested without a window | logic in the view |
| A `project`-layer rule is the locked one | the data says it; the board hardcodes one rule | hardcoding `pipe-to-shell` |
| A locked rule opens the dialog with the primary disabled | acceptance criterion | an inert button |
| Rule meaning copy keyed `hub.guard.rule.<id>` | i18n in both catalogs | strings in the table |
| `preset`, `protected`, `allowed`, `last` are read only | no CLI write is in the issue's scope | invented writes |
| Writes run through `HubView::confirm` and re-read the page on exit 0 | one path for every dialog | a second runner |
| `task.rm` goes over the socket, the rest through the runner | `task.rm` is a core method; the rest are CLI only | spawning git |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-guard-01`: plan, deck, `crates/core/src/hub_guard.rs`, `GuardLevels` in the protocol.

- [x] **T1** RED `hub_guard::tests::loosening_a_rule_needs_confirmation`; GREEN `classify`.
- [x] **T2** RED floor set cannot go above its built-in level; GREEN `allowed_levels`.
- [x] **T3** RED argument builder of the level write; GREEN `level_args`.
- [x] **T4** RED protocol decodes a saved `guard.levels` sample; GREEN `GuardLevels`.

PR 2 `feat/hub-guard-02`: Guard page, levels, the loosen dialog.

- [x] **T5** RED host case: loosening opens the dialog with Cancelar focused; the CLI runs only on confirm; exit 0 re-reads `guard.levels`.
- [x] **T6** RED host case: a project-locked rule opens the dialog with the primary disabled and runs nothing.

PR 3 `feat/hub-secrets-01`: `hub_secrets.rs`, `SecretsLs`, the Secretos page, Definir, Generar, Pasar un .env.

- [x] **T7** RED `hub_secrets` rows model: entries else names as Guardado; sections.
- [x] **T8** RED host case: Definir runs `secrets set NAME` in a Tty job; exit 0 re-reads `secrets.ls`.

PR 4 `feat/hub-destructive-01`: delete secret, sandbox reset and remove, uninstall, restore.

- [x] **T9** RED argument builders; host case: each opens with Cancelar focused and runs only on confirm.

PR 5 `feat/hub-destructive-02`: the task copy dialog (`task.rm`, dirty, has_children).

- [ ] **T10** RED `task_rm` outcome classification; host case for the three variants.

Gates per push: fmt, clippy `-D warnings`, `cargo test --workspace --no-fail-fast`, `scripts/check-docs.sh`.

## Left out

- Presets, "Probar un comando", Añadir a archivos protegidos, "Permitir este comando exacto": no write is in scope.
- Último uso and Usados en el código: no source (aval#467).
- Definir and Enviar a Dokploy on the Secretos page: the runner has no way to type a value, and a value must not pass through the UI; Dokploy needs a server URL and app id no source gives.
