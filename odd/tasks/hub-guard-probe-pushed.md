# Hub: guard.why probe, Dokploy last push, destructive visual (#47)

Part of #47. Core: aval#498 (`guard.why`, `secrets.ls dokploy.pushed`).

## Done on main (not rebuilt)

- Guard page: 11 rules, levels, layers, loosen dialog with Cancelar focused, floor and project lock, preset, protected, allowed, Ultimo bloqueo, visual dark and light.
- Secretos page: entries, dev/prod tabs, Ultimo uso, Generar, Eliminar, Pasar un .env, Enviar a Dokploy dialog, visual dark and light.
- Destructive dialogs (secret, reset, remove, uninstall, restore, task): built; no visual check against ModalsDestructive.
- Protocol: `guard.levels`, `secrets.ls` with `last_used` and `dokploy {url, app}`.

## Missing

1. `guard.why` request and `dokploy.pushed` in protocol + fake fixtures.
2. "Ultimo envio" line in the Enviar al servidor card (needs `pushed`).
3. "Probar un comando" section on Guard (needs `guard.why`).
4. Visual check of ModalsDestructive, dark and light.
5. Definir...: needs a masked tty value field in the hub; not planned here.
6. Usados en el codigo and agent/cwd on Ultimo bloqueo: no core source (aval#480, #482 not in #498).

## Tasks

1. [x] PR 1: protocol `GuardWhy`, `DokployTarget.pushed`, fixtures, tests.
2. [x] PR 2: Ultimo envio line + Probar un comando section, i18n, visual.
3. [ ] PR 3: ModalsDestructive visual check, numbers in docs/build.md.
