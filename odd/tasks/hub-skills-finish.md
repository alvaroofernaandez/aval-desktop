# Hub: Skills y herramientas, close the board gaps (#51)

Part of #51. Core gap: none (plain CLI reads and tty writes, `docs/contract.md`).

## Goal

The page matches the HubSkills board: a framed table, a bar per skill row, the side cards of
each tab, one read on open, and every switch asks before it writes.

## Facts read before planning

- Board `HubSkills`: table in a rounded `raised` frame with header, rows and (Skills) a total
  footer on `panel`; "Ocupa" of a skill is a 48 px bar sized against the largest skill; a tool
  shows "x %" and its tool count. Side column 284 px: Skills has Lo que ocupan / Qué hace el
  interruptor / Cómo se calcula; Herramientas has Lo que ocupan / Qué desactivar (Revisar
  buttons) / Comprobar costes. The lede under the title changes with the tab; the hint line
  sits left of the probe button and a receipt replaces it.
- `HubView::new` reads the page and the frame then sets the folder and reads again: two runs
  of each read on open, the first without the folder.
- Switching on writes straight from the row; #51 says a toggle shows the preview first.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `new` does not read the page; the frame calls `show` once the folder is set | one read, in the right folder; the same fix covers Notes, Decks, Memory, Backups | skipping only the Skills read |
| Switching on opens the same preview ("¿Activar X?", "Ocupará") | AC: a toggle shows the preview, then the CLI | a direct write |
| Direction of the write comes from the row's state at confirm time | no new field on the page state | a stored on/off flag |
| Six Lucide icons copied from the board, tested against it | the side cards draw them | text-only bullets |

## Tasks

- [x] **T1** RED opening reads once per list; GREEN `new` stops reading, the frame calls `show`.
- [x] **T2** RED core: the cost of an item is in the preview; RED host: on opens the preview and confirm runs `on`; GREEN.
- [x] **T3** Table frame, bar per skill row, receipt pill, per-tab lede, probe next to the hint (visual).
- [x] **T4** Side cards of both tabs, six icons, i18n es/en (visual limits only tighten).
- [ ] **T5** Gates, PR "Part of #51".

## Not done (needs a core method or a board that does not exist)

- Preview dialog layout of the board (icon tile, progress bar, "Vista previa" chip, command
  box with the backup file): the CLI prints no such preview; the dialog keeps its facts.
- Brand marks (github, anthropic) on tool rows: the app has no brand icon set for them.
- Preview scenes (`preview`, `preview-used`) are not in the visual check: the dialog differs from the board as above.
