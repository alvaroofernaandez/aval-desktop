//! The `table` panel model (#15): unit-aware, stable, null-last sorting.

use aval_desktop_core::panels::table::{
    Dir, Family, Table, cell_text, cycle, parse_unit, sort_rows,
};
use serde_json::{Value, json};

fn col(cells: &[Value]) -> Vec<Vec<Value>> {
    cells.iter().map(|c| vec![c.clone()]).collect()
}

#[test]
fn sort_orders_by_unit_value() {
    let rows = col(&[json!("2 s"), json!("900 ms"), json!("1 min")]);
    assert_eq!(sort_rows(&rows, 0, Dir::Asc), vec![1, 0, 2]);
    assert_eq!(sort_rows(&rows, 0, Dir::Desc), vec![2, 0, 1]);
}

#[test]
fn parse_unit_converts_to_the_base_unit() {
    let q = |v: Value| parse_unit(&v).map(|q| (q.value, q.family));
    assert_eq!(q(json!("2 s")), Some((2000., Family::Time)));
    assert_eq!(q(json!("1.5 h")), Some((5_400_000., Family::Time)));
    assert_eq!(q(json!("2 KB")), Some((2048., Family::Size)));
    assert_eq!(q(json!("12%")), Some((12., Family::Percent)));
    assert_eq!(q(json!(7)), Some((7., Family::Plain)));
    assert_eq!(q(json!("2 parsecs")), None);
    assert_eq!(q(json!("fast")), None);
    assert_eq!(q(json!(null)), None);
}

#[test]
fn sort_is_stable_nulls_last() {
    let rows = col(&[json!(2), json!(null), json!(1), json!(2), json!(null)]);
    assert_eq!(sort_rows(&rows, 0, Dir::Asc), vec![2, 0, 3, 1, 4]);
    assert_eq!(sort_rows(&rows, 0, Dir::Desc), vec![0, 3, 2, 1, 4]);
    let short = vec![
        vec![json!(3), json!(1)],
        vec![json!(1)],
        vec![json!(2), json!(0)],
    ];
    assert_eq!(sort_rows(&short, 1, Dir::Asc), vec![2, 0, 1]);
}

#[test]
fn text_sort_is_case_insensitive() {
    let rows = col(&[
        json!("banana"),
        json!("Apple"),
        json!("cherry"),
        json!("apple"),
    ]);
    assert_eq!(sort_rows(&rows, 0, Dir::Asc), vec![1, 3, 0, 2]);
}

#[test]
fn a_mixed_column_sorts_as_text() {
    let rows = col(&[json!("10 s"), json!("n/a"), json!("9 s")]);
    assert_eq!(sort_rows(&rows, 0, Dir::Asc), vec![0, 2, 1]);
    let families = col(&[json!("5 s"), json!("3 MB"), json!("1 s")]);
    assert_eq!(sort_rows(&families, 0, Dir::Asc), vec![2, 1, 0]);
}

#[test]
fn sort_cycle_asc_desc_original() {
    let a = cycle(None, 1);
    assert_eq!(a, Some((1, Dir::Asc)));
    let d = cycle(a, 1);
    assert_eq!(d, Some((1, Dir::Desc)));
    assert_eq!(cycle(d, 1), None);
    assert_eq!(cycle(d, 2), Some((2, Dir::Asc)));
}

fn payload(cols: &[&str], rows: Value) -> Value {
    json!({"title": "Casos", "columns": cols, "rows": rows})
}

#[test]
fn from_payload_reads_title_columns_and_rows() {
    let p = payload(&["a", "b"], json!([[1, "x"], [2]]));
    let t = Table::from_payload("t1", 3, &p).expect("a table");
    assert_eq!((t.id.as_str(), t.rev), ("t1", 3));
    assert_eq!(t.title.as_deref(), Some("Casos"));
    assert_eq!(t.columns, vec!["a", "b"]);
    assert_eq!(t.rows.len(), 2);
    assert_eq!(Table::from_payload("t", 1, &json!({"columns": "a"})), None);
    assert_eq!(
        Table::from_payload("t", 1, &json!({"columns": [1], "rows": []})),
        None
    );
    assert_eq!(
        Table::from_payload("t", 1, &json!({"columns": ["a"], "rows": [3]})),
        None
    );
}

#[test]
fn rev_bump_keeps_sort_column() {
    let mut t =
        Table::from_payload("t", 1, &payload(&["a", "b"], json!([[2, "x"], [1, "y"]]))).unwrap();
    t.cycle(1);
    t.cycle(1);
    assert_eq!(t.sorted(), Some((1, Dir::Desc)));
    // The column moved: kept by name.
    assert!(t.show(2, &payload(&["z", "b"], json!([["p", "m"], ["q", "n"]]))));
    assert_eq!(t.sorted(), Some((1, Dir::Desc)));
    assert_eq!(t.order(), vec![1, 0]);
    // The column is gone: back to the original order.
    assert!(t.show(3, &payload(&["z"], json!([["p"], ["q"]]))));
    assert_eq!(t.sorted(), None);
    assert_eq!(t.order(), vec![0, 1]);
}

#[test]
fn an_old_or_repeated_rev_changes_nothing() {
    let mut t = Table::from_payload("t", 5, &payload(&["a"], json!([[1]]))).unwrap();
    assert!(!t.show(5, &payload(&["a"], json!([[9]]))));
    assert!(!t.show(4, &payload(&["a"], json!([[9]]))));
    assert!(!t.show(6, &json!({"columns": 3})));
    assert_eq!(t.rows, vec![vec![json!(1)]]);
    assert_eq!(t.rev, 5);
}

#[test]
fn cell_text_is_compact_json_and_truncates() {
    assert_eq!(cell_text(&json!("hi"), 10), "hi");
    assert_eq!(cell_text(&json!(null), 10), "");
    assert_eq!(cell_text(&json!({"a": [1, 2]}), 40), r#"{"a":[1,2]}"#);
    assert_eq!(cell_text(&json!({"a": [1, 2]}), 5), "{\"a\"…");
}

#[test]
fn row_label_joins_the_first_cells_and_cuts() {
    let t = Table::from_payload(
        "t",
        1,
        &payload(
            &["a", "b", "c"],
            json!([["x::y", "0,64 s", null, 9], ["z"]]),
        ),
    )
    .unwrap();
    assert_eq!(t.row_label(0, 60), "x::y · 0,64 s");
    assert_eq!(t.row_label(0, 8), "x::y · …");
    assert_eq!(t.row_label(1, 60), "z");
    assert_eq!(t.row_label(5, 60), "");
}
