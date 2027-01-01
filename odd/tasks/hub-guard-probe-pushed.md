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
3. [x] PR 3a: the shared pieces of a dialog that asks (`dialogs/view.rs`, `maintenance/ask.rs`),
   on Guard's loosen and Backups' Restaurar; uninstall and restore say they can be undone.
4. [x] PR 3b: secret, test environment and uninstall as ModalsDestructive draws them, with
   its visual check and the numbers in docs/build.md.
5. [x] PR 4: the task copy dialog with its dirty and has_children variants (core: aval#508).
   Nothing opens it yet: the list of copies is not part of #47.

Rule when two boards draw the same dialog: the board of the page where it opens wins.

## Gaps against ModalsDestructive

- "Creado" of a test environment: core does not say when it was made; the folder is shown.
- "Ver los 12 sitios que cambia" of uninstall: no source in core.
- "(se queda)" and "Solo se borra esta carpeta" of a copy: core deletes a merged branch, so the
  dialog says the branch goes only when it is already merged.
