# Hub: Skills y herramientas page (#51)

The page `hub.open_skills`: the skills and the MCP tools of other apps with what each
costs in every conversation, a preview before a toggle, and Comprobar costes.

## Goal

A person opens Skills y herramientas, sees each skill and tool with its tokens as a share
of 200.000, uses, scope and state, switches one off after a preview, and measures the
costs of the tools. Nothing writes when the page opens.

## Facts read before planning

Read in the aval source (`cmd/aval/skills.go`, `mcp.go`, `internal/agent/{skills,mcp}`):

- `aval skills --json` -> `{window_days, total_tokens, skills[{name, scope
  global|project|plugin, state on|off|name-only, path, chars, tokens, calls}]}`.
  `total_tokens` leaves out the skills that are off. It reads the project of the cwd.
- `aval mcp --json [--probe] [--recommend]` -> `{window_days, tokens_are, servers[{name,
  scope user|local|project|connector, project?, transport, enabled, hash?,
  cost{status ok|no data, reason?, tokens, tools}, calls_30d}], recommend?[names]}`.
  A `connector` row (claude.ai) is never probed and never switched.
- Writes: `aval skills off|on NAME`, `aval mcp off|on NAME` (Tty runner, in the space's folder).
  A repeated write prints "(already)" and still exits 0.
- The recommend list is names only; the saving comes from the row's own cost.
- The board shows data the CLI lacks: the "Origen" of a path, the settings file of a
  write (`~/.claude/settings.json`) and its `.bak`, and "En tu equipo / En internet"
  derives from `transport` only. Not drawn: the details block of the preview beyond
  the command, and the bar width per skill is drawn from `tokens`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Reads are Plain-mode CLI jobs through the hub runner | issue: no protocol method | a socket call |
| `hub_skills.rs` parses, formats and builds arguments | pure, tested without a window | logic in the view |
| `thousands` groups from 4 digits ("1.157") and `percent` writes "0,6 %" | the copy says so; `format_number` of es-ES starts at 5 digits | reusing `format_number` for tokens |
| The preview is the page's own overlay, state in `features/hub/skills.rs` | `maintenance.rs` is shared with other pages in flight | a new `Kind` in the shared dialog |
| Opening runs `aval skills --json` and `aval mcp --json` only; `--probe` only on Comprobar costes | opening is read-only | probing on open |
| A probe failure keeps the previous table and shows a warn line | undrawn state D12 | clearing the table |
| `name-only` and connector rows are text, not a switch | issue | a disabled switch |

## Tasks

Chained PRs, each under 400 changed lines, each based on the previous.

PR 1 `feat/hub-skills-01`: pure model in `hub_skills.rs`.

- [x] **T1** RED `skills_json_sample_parses`; GREEN `parse_skills`.
- [x] **T2** RED `mcp_json_sample_parses` (cost ok, no data with reason, connector); GREEN `parse_mcp`.
- [x] **T3** RED "1.157" and "0,6 %"; GREEN `thousands`, `percent`.
- [x] **T4** RED argument builders and the preview model (saved tokens, uses, recommend list); GREEN.

PR 2 `feat/hub-skills-02`: the page, both tabs, empty and error states.

- [x] **T5** RED host case: opening reads both and lists rows; GREEN reads, page, nav on.
- [x] **T6** RED empty, error with Reintentar; GREEN.

PR 3 `feat/hub-skills-03`: preview, toggle, Comprobar costes.

- [x] **T7** RED host case: a toggle opens the preview and runs the CLI after confirm, then reads again; GREEN.
- [x] **T8** RED Comprobar costes runs `--probe`, a failure keeps the table; GREEN.

## Not built

The details block of the preview beyond the command, a toggle to switch a tool on from
the preview, the visual check of the five scenes (no way to shoot the app here).
