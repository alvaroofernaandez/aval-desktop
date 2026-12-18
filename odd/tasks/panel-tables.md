# Panel tables (#15)

An agent shows a `table` panel (`ui.shown` kind `table`, payload
`{title?, columns, rows}`); the window draws it read-only, sortable by any
column, and scrolls 10,000 rows smoothly. No `ui.answer` is ever sent.

## Goal

A docked card outside the decision queue: header cells sort (click, or Left,
Right and Enter), rows pin, "Cerrar" hides it locally, empty says "Sin filas".

## Facts read before planning

- `ui.shown` reaches the frame as `UiListed` through `FrameView::on_ui_shown`.
- `Pin` already has kinds `row` and `table` (#16); the protocol carries `id`,
  `rev` and `payload`, so core needs to add nothing.
- `design/out/TablePins` does not exist: the visual check is skipped.
- The board's "Vista como tabla" header and "Ver la salida original" belong to
  the runner-output conversion, out of this issue: not built.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Table model in `panels/table.rs`, re-exported from `panels` | `panels.rs` is already 430 lines | Growing `panels.rs` |
| Numeric compare decided per column, not per pair | pairwise mixed compare is not a total order and can panic `sort_by` | Pairwise compare |
| Sort kept by column name across revs | columns may move between revs | Keeping the index |
| Lower or equal `rev` is ignored | a stale event must not undo a newer table | Last event wins |
| Rows are `uniform_list` items | only visible rows are built (ADR 0003 pending: hypothesis) | Building all rows |

## Tasks (one PR each, under 400 lines)

- [ ] **T1** core: `parse_unit`, `sort_rows`, cycle, `Table`, rev merge.
  RED first: `sort_orders_by_unit_value`.
- [ ] **T2** app: card, header sort by click and keys, "Sin filas", "Cerrar",
  cells not editable, i18n es and en. RED: `header_click_and_arrow_enter_sort`.
- [ ] **T3** pins ("Fijar"), bench `table-10000`, docs; `Closes #15`.

## Out of scope

Runner-output conversion, glyph mapping, filter, resize, export, editing.
