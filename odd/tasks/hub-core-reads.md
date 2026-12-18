# Hub core reads (#46, slice 2)

Switch the hub's Resumen to core's `update.check`, `hooks.ls` and `hello.started`
(aval#455). No new CLI capture; `aval version` stays for the installed version.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `update.check` replaces `aval update --check`; a failed read only hides the banner | the version comes from the CLI, the update is extra | failing the Versión card |
| `hooks.ls` and uptime are cards with Load/Failed/retry | an older core answers `bad_request`; the card says so | hiding the failure |
| `cwd` of the active workspace folder, only if absolute | a relative cwd is `bad_request` | always none |
| Uptime formatted in `crates/core` from `agents::epoch` | pure, unit tested | formatting in the view |

## Tasks

- [ ] **T1** protocol: `Hello.started`, `UpdateCheck`, `HooksLs` via `request!`; fixture + `tests/hub.rs`.
  - RED: `crates/protocol/tests/hub.rs` asserts started, update.check and hooks.ls results; old core fixture gives `bad_request` and no `started`.
- [ ] **T2** core: `hub::uptime`, `hub::HookCounts`; drop `parse_update`.
  - RED: unit tests in `crates/core/src/hub.rs`.
- [ ] **T3** app: reads, cards (Hooks, Conexion uptime), i18n es/en, remove `aval_version::update_check*`.
  - RED: host cases in `crates/app/tests/cases/hub.rs`.
