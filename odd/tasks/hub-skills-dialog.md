# Hub: Skills y herramientas, the toggle dialog of the board (#51)

Closes #51 if the dialog matches the `preview` and `preview-used` scenes. Core gap: none.

## Goal

The "¿Desactivar X?" dialog draws what `HubSkills.dc.html` draws: icon tile, "Vista previa"
chip, before/after meter bar, facts, warn box for a used item, undo line, the multi-line
details box and the "esc para cancelar" hint.

## Facts read before planning

- Board dialog: 540 wide, 20 padding, radius 12, `border` colour, 28 px tile (power icon on
  `sel`, triangle-alert on `warnBg` when used), 8 px meter (`fg` kept, hatched moved part:
  `strong`, `warn` when used), facts label column 72, warn box, undo line with `ok` icon,
  details box on `panel` with 5 mono lines, footer with `esc` cap and "para cancelar".
- Details lines come from the board script: command (+ " (MCP, <project>)" for a tool),
  settings file and key, `copia: <file>.aval-{skills,mcp}.bak`, tokens ("N tokens en M
  herramientas", "tokens: sin medir"), `deshacer: <inverse command>`. The CLI prints no such
  preview, so the lines are derived from the board, not read from `aval`.
- Switching on has no board scene: it reuses the layout with the inverse numbers.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Meter fractions and details lines are pure functions in `hub_skills` | testable without a window | computing them in the view |
| One new icon, `power`, copied from the board | the idle tile draws it | a text glyph |
| Visual limits drop to the new drift plus the sibling margin (1.5 points) | the cases guard the result | leaving the loose limits |

## Tasks

- [ ] **T1** RED core: meter fractions and details lines; GREEN.
- [ ] **T2** `power` icon (RED: ui_icons test), i18n es/en keys.
- [ ] **T3** Dialog view as the board; fixture folder; lower visual limits.
- [ ] **T4** Gates, PR.
