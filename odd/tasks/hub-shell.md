# Hub shell: sheet, nav, entry points and Resumen (#46, slice 1)

Issue #46, milestone aval hub, size `l`. This plan is slice (1) of the issue's
own split: frame, nav, palette and chip entry, with the Resumen cards. The
runner and the dialogs (slices 2 to 4) are out. Two chained PRs.

## Goal

`⌘⇧A`, the sidebar aval chip and the palette open the hub sheet at the board's
size; Esc closes it and focus returns; Resumen shows its cards from `hello` and
the `aval` CLI reads, in dark and light.

## Facts read before planning

- `design/canvas/HubOverview.dc.html`: a 1184x744 sheet at (48, 56) over a
  scrim, radius 14, 52 px header, 220 px nav, 964 px page. Cards: Version,
  Doctor, Conexion, Hooks. The issue says "five cards"; the board draws four
  sections (Agentes is a row of Conexion). I build what is drawn.
- The nav lists 4 groups and **10** pages (Resumen, Copias; Guard, Secretos;
  Relay, Notes, Memoria, Skills; Decks, Versiones), and the issue lists 10
  action ids. The issue and the brief say "nine"; the test keeps the mandated
  name and asserts 10.
- "The aval chip" is the sidebar footer ("Conectado a aval"); the title bar
  chip only shows when the link is not Ready.
- `hello` returns `{version: u32}` (protocol version) only: no aval version,
  no uptime (G10). `Connection::open` already says it.
- Real samples: `aval doctor --json` is an array of `{id,status,message,fixable}`;
  `aval version` prints `aval <v> (os/arch)` then `commit:` and `built:` lines.
  `aval update --check` only works with `--channel stable` and its text is
  localized: `stable: X is available (running Y)`. Unverified against a release.
- `cmd-shift-a` is free in `crates/core/src/keys.rs`.
- Kanban pattern: a `Gh` trait faked in host tests; here one injected fn.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure model in `core/src/hub.rs` with in-file `hub::tests` | the issue names that test path | a file in `core/tests` |
| Nine unbuilt pages use `Gate::Pending` in the registry | the palette already greys those out; each page issue flips its gate | a hub-only disabled list |
| Palette entries sit in the Settings chip | no new chip, no palette layout change | a sixth chip |
| One injected `Reads` fn runs `aval <args>`, tests fake it | the brief asks for it; mirrors `Gh` | three separate readers |
| Update check runs `update --check --channel stable`, English text parsed, no match = no banner | bare `--check` fails on a source checkout | parsing localized prose as an error |
| Hooks card shows title and explainer, no count; Conexion has no uptime row | no stable source (issue hypothesis, G10) | inventing numbers |
| No search field in the header | a field that does nothing is worse than none | drawing a dead input |
| Cards: loading placeholder, "No se pudo leer" + "Reintentar" | issue D12 | silent empty cards |

## Tasks

PR 1 `feat/hub-01-shell`

1. Plan and deck. Commit `docs(plan): hub shell`.
2. RED `hub::tests::nav_has_four_groups_and_nine_pages`, then GREEN `hub.rs`
   (`Page`, `NAV`, action ids). RED a keys test: `hub.open` is `cmd-shift-a`,
   `hub.open_overview` open, the others pending. GREEN registry + `hub.*` /
   `keys.action.hub.*` in es.toml and en.toml.
3. RED host test `the_hub_opens_from_the_action_and_esc_closes_it_with_focus_back`;
   GREEN `features/hub/{mod,shell}.rs`, `frame/hub.rs`, chip click (`Pick::Hub`).

PR 2 `feat/hub-02-overview`

4. RED `hub::tests` parse doctor, version, update samples; GREEN parsers and
   the card state (loading, ready, failed) in `hub.rs`.
5. RED host test with a fake reads fn: cards show the data, a failure shows
   "No se pudo leer", "Reintentar" reads again. GREEN `overview.rs`, `reads.rs`.
6. Visual cases `HubOverview` dark and light (the sheet crop); add the board to
   the CI shoot list.

Gates: fmt, clippy -D warnings, test --workspace, test --test visual, check-docs.
