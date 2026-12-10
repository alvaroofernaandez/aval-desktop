use aval_desktop::features::terminal::resize::{ResizeGate, cells};
use aval_desktop::features::terminal::screen::Size;
use aval_desktop_protocol::types::CellSize;

fn size(cols: usize, rows: usize) -> Size {
    Size { cols, rows }
}

fn want(cols: u16, rows: u16) -> Option<CellSize> {
    CellSize::new(cols, rows)
}

#[test]
fn cells_stay_inside_what_core_takes() {
    assert_eq!(cells(size(100, 30)), want(100, 30).unwrap());
    assert_eq!(cells(size(0, 0)), want(1, 1).unwrap());
    assert_eq!(cells(size(70_000, 9)), want(65535, 9).unwrap());
}

#[test]
fn the_gate_sends_the_first_size_and_each_change_once() {
    let mut gate = ResizeGate::default();
    assert_eq!(gate.next(size(100, 30), false), want(100, 30));
    assert_eq!(gate.next(size(100, 30), false), None, "unchanged");
    assert_eq!(gate.next(size(90, 25), false), want(90, 25));
    assert_eq!(gate.next(size(90, 25), false), None);
}

#[test]
fn a_resend_repeats_the_size_core_lost() {
    let mut gate = ResizeGate::default();
    gate.next(size(100, 30), false);
    assert_eq!(gate.next(size(100, 30), true), want(100, 30));
    assert_eq!(gate.next(size(100, 30), false), None, "once");
}
