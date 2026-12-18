# Hub: Guard and Secretos, close the board gaps (#47)

Part of #47. Core gap: none for the parts below (`guard.levels`, `secrets.ls`, CLI writes via the runner).

## Goal

Guard and Secretos match their boards for everything core already serves. Two chained PRs.

## Facts read before planning

- The guard CLI has a `preset` subcommand (strict, balanced, relaxed; tty only); `guard.levels.preset` says the current one.
- `aval secrets set NAME` prompts for the value in a terminal; `aval secrets push dokploy` merged (aval#484); `secrets.ls` serves `env`, `last_used` and `dokploy {url, app}`.
- The guard `why` subcommand prints localized prose and there is no `guard.why` method: Probar un comando stays out.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| PR 1: Nivel de cuidado + lock icons | the preset is in core already and the lock is drawing only | waiting for the probe |
| PR 2: dev/prod tabs, Definir, Enviar al servidor | all served by `secrets.ls` + CLI | one 400+ line PR |
| Probar un comando left out | no stable machine output; parsing localized prose is brittle | scraping the CLI text |
| A value is never read or logged | issue rule; Definir opens a tty where the CLI prompts | a value field in the UI |

## Tasks

1. [x] PR 1: core preset args + preset change classification (RED first), i18n, control in Guard, lock icons, visual.
2. [x] PR 2: core env filter and push names, Dokploy target and last use decoded, dev/prod tabs, Entorno and Ultimo uso columns, Enviar al servidor card.
3. [ ] Definir...: needs a masked value field typed into a PTY (or the core terminal of the ask card); not in this plan.
