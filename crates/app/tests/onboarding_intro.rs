//! The intro's timeline: the Onboarding board's `TL`, `MARK`, `START` and `GATHER`.

use aval_desktop::features::onboarding::intro::{
    CURSOR_CELL, MARK, Phase, READY_MS, WORD, dots, final_frame, phase, typed,
};

#[test]
fn the_phases_begin_where_the_board_says() {
    assert_eq!(phase(0), Phase::Dark);
    assert_eq!(phase(299), Phase::Dark);
    assert_eq!(phase(300), Phase::Cursor);
    assert_eq!(phase(1100), Phase::Wake);
    assert_eq!(phase(2300), Phase::Gather);
    assert_eq!(phase(3600), Phase::Mark);
    assert_eq!(phase(4500), Phase::Tag);
    assert_eq!(phase(5600), Phase::Steps);
    assert_eq!(phase(6300), Phase::Wire);
    assert_eq!(phase(8100), Phase::Done);
    assert_eq!(phase(READY_MS), Phase::Ready);
    assert_eq!(phase(60_000), Phase::Ready);
}

#[test]
fn the_name_is_typed_one_letter_every_55_ms_from_3700() {
    assert_eq!(typed(3699), 0);
    assert_eq!(typed(3700), 1);
    assert_eq!(typed(3700 + 55 * 3), 4);
    assert_eq!(typed(3700 + 55 * 11), WORD.len());
    assert_eq!(typed(60_000), WORD.len());
}

#[test]
fn the_mark_is_24_cells_on_an_11_by_9_crop() {
    assert_eq!(MARK.len(), 24);
    assert!(MARK.iter().all(|&(x, y)| x < 11 && y < 9));
}

#[test]
fn only_the_cursor_cell_is_lit_in_the_cursor_phase() {
    let lit: Vec<usize> = dots(500)
        .iter()
        .enumerate()
        .filter(|(_, d)| d.lit)
        .map(|(k, _)| k)
        .collect();
    assert_eq!(lit, vec![CURSOR_CELL]);
    assert!(dots(100).iter().all(|d| !d.lit));
    assert!(dots(1200).iter().all(|d| d.lit));
}

#[test]
fn the_cells_gather_then_settle_on_the_mark() {
    let start = dots(2000);
    assert_eq!((start[0].x, start[0].y), (9.0, 18.0));
    let gathered = dots(3599);
    for (k, &(mx, my)) in MARK.iter().enumerate() {
        assert_eq!(
            (gathered[k].x, gathered[k].y),
            (26.0 + f32::from(mx), 16.0 + f32::from(my))
        );
    }
    let end = final_frame();
    for (k, &(mx, my)) in MARK.iter().enumerate() {
        assert_eq!(
            (end[k].x, end[k].y),
            (6.0 + f32::from(mx), 16.0 + f32::from(my))
        );
    }
    let mid = dots(2300 + 425 + 190)[0];
    assert!(mid.x > 9.0 && mid.x < 26.0 + 8.0, "in flight: {mid:?}");
}

#[test]
fn the_final_frame_is_the_one_the_timeline_ends_on() {
    assert_eq!(final_frame(), dots(READY_MS));
}
