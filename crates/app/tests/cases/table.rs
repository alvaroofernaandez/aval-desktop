//! Host cases for the agent's table panel (#15): drawn beside the panes,
//! sorted by header with the mouse or the keys, read-only, closed locally.

use super::*;
use aval_desktop_core::panels::Pin;
use aval_desktop_protocol::types::UiListed;
use serde_json::json;

fn shown(rev: u64, columns: serde_json::Value, rows: serde_json::Value) -> UiListed {
    UiListed {
        id: "t1".into(),
        kind: "table".into(),
        rev,
        payload: json!({"title": "Casos", "columns": columns, "rows": rows}),
        answered: false,
    }
}

fn cases(rev: u64) -> UiListed {
    shown(
        rev,
        json!(["Caso", "Tiempo"]),
        json!([["b", "2 s"], ["a", "900 ms"], ["c", "1 min"]]),
    )
}

/// Row order and sorted column of the table drawn.
fn view(
    cx: &VisualTestAppContext,
    frame: &Entity<FrameView>,
) -> Option<(Vec<usize>, Option<usize>)> {
    frame.read_with(cx, |v, _| {
        v.table().map(|t| (t.order(), t.sorted().map(|s| s.0)))
    })
}

pub fn header_click_and_arrow_enter_sort() {
    let (mut cx, _window, frame) = open();
    assert_eq!(view(&cx, &frame), None);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(cases(1), cx));
    assert_eq!(view(&cx, &frame), Some((vec![0, 1, 2], None)));
    // Mouse: ascending, descending, original.
    frame.update(&mut cx, |v, cx| v.table_sort(1, cx));
    assert_eq!(view(&cx, &frame), Some((vec![1, 0, 2], Some(1))));
    frame.update(&mut cx, |v, cx| v.table_sort(1, cx));
    assert_eq!(view(&cx, &frame), Some((vec![2, 0, 1], Some(1))));
    frame.update(&mut cx, |v, cx| v.table_sort(1, cx));
    assert_eq!(view(&cx, &frame), Some((vec![0, 1, 2], None)));
    // Keys: Right moves to the header, Enter sorts it; the ends hold.
    let key = |cx: &mut VisualTestAppContext, k: &str| frame.update(cx, |v, cx| v.table_key(k, cx));
    assert!(key(&mut cx, "right"));
    assert!(key(&mut cx, "right"));
    assert_eq!(frame.read_with(&cx, |v, _| v.table_cursor()), 1);
    assert!(key(&mut cx, "enter"));
    assert_eq!(view(&cx, &frame), Some((vec![1, 0, 2], Some(1))));
    assert!(key(&mut cx, "left"));
    assert!(key(&mut cx, "left"));
    assert_eq!(frame.read_with(&cx, |v, _| v.table_cursor()), 0);
    assert!(key(&mut cx, "enter"));
    assert_eq!(view(&cx, &frame), Some((vec![1, 0, 2], Some(0))));
}

pub fn rev_bump_keeps_sort_column() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(cases(1), cx);
        v.table_sort(1, cx);
        v.on_ui_shown(shown(2, json!(["Tiempo"]), json!([["5 s"], ["1 s"]])), cx);
    });
    assert_eq!(view(&cx, &frame), Some((vec![1, 0], Some(0))));
}

pub fn cells_are_not_editable() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| v.on_ui_shown(cases(1), cx));
    let before = frame.read_with(&cx, |v, _| v.table().cloned());
    for k in ["a", "backspace", "space", "f2", "delete"] {
        assert!(!frame.update(&mut cx, |v, cx| v.table_key(k, cx)), "{k}");
    }
    assert_eq!(frame.read_with(&cx, |v, _| v.table().cloned()), before);
}

pub fn an_empty_table_says_sin_filas() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, json!(["Caso"]), json!([])), cx)
    });
    assert_eq!(view(&cx, &frame), Some((vec![], None)));
    assert_eq!(aval_desktop_core::i18n::t("table.empty"), "Sin filas");
}

pub fn closing_hides_it_here_until_a_newer_revision() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(cases(1), cx);
        v.table_close(cx);
    });
    assert_eq!(view(&cx, &frame), None);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(cases(1), cx));
    assert_eq!(view(&cx, &frame), None, "the same rev stays closed");
    frame.update(&mut cx, |v, cx| v.on_ui_shown(cases(2), cx));
    assert!(view(&cx, &frame).is_some());
}

pub fn a_table_is_not_a_checklist() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| v.on_ui_shown(cases(1), cx));
    assert!(frame.read_with(&cx, |v, _| v.checklist().is_none()));
}

pub fn ten_thousand_rows_draw_and_sort_without_building_them_all() {
    let (mut cx, _window, frame) = open();
    let rows: Vec<_> = (0..10_000)
        .map(|i| json!([format!("t{i}"), format!("{} ms", 10_000 - i)]))
        .collect();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, json!(["Caso", "Tiempo"]), json!(rows)), cx);
        v.table_sort(1, cx);
    });
    cx.run_until_parked();
    assert_eq!(view(&cx, &frame).unwrap().0[0], 9_999);
}

pub fn a_row_and_the_table_pin_with_their_kinds() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(cases(1), cx);
        v.table_sort(1, cx);
    });
    let (row, table) = frame.read_with(&cx, |v, _| (v.table_row_pin(0), v.table_pin()));
    // Sorted by time, the first row shown is "a · 900 ms".
    assert_eq!(row, Some(Pin::row("a · 900 ms")));
    assert_eq!(table, Some(Pin::table("Casos")));
    assert_eq!(frame.read_with(&cx, |v, _| v.table_row_pin(9)), None);
}
