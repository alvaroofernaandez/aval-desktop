//! The commit modal of the git panel (#19): its phases and what each says.

use aval_desktop_core::git::{Commit, Phase, Totals, last_lines};

fn commit() -> Commit {
    let totals = Totals {
        files: 3,
        add: 145,
        del: 8,
    };
    Commit::preview("feat: review pane", "feat/review-pane", totals, 2)
}

#[test]
fn the_preview_says_what_goes_in_and_what_stays_out() {
    let card = commit().card();
    assert_eq!(card.title, "Commit de 3 archivos en feat/review-pane");
    assert_eq!(
        card.body,
        "3 archivos, 145 líneas añadidas y 8 quitadas. Los 2 archivos sin preparar se quedan fuera."
    );
}

#[test]
fn only_a_preview_starts_and_esc_hides_the_run_not_the_commit() {
    let mut c = commit();
    assert!(c.start());
    assert_eq!(c.phase, Phase::Run);
    assert!(!c.start(), "a running commit does not start again");
    assert_eq!(c.card().title, "Haciendo commit de 3 archivos");
    c.hide();
    assert!(c.hidden);
    assert_eq!(c.phase, Phase::Run, "the commit goes on");
}

#[test]
fn a_finished_commit_shows_the_result_or_gits_last_lines() {
    let mut done = commit();
    done.start();
    done.hide();
    done.finish(Ok("a1b2c3d".into()));
    assert_eq!(done.phase, Phase::Done("a1b2c3d".into()));
    assert!(!done.hidden, "the result is always shown");
    let card = done.card();
    assert_eq!(card.title, "Commit hecho");
    assert_eq!(
        card.body,
        "3 archivos, +145 \u{2212}8. No se ha hecho push."
    );

    let mut failed = commit();
    failed.start();
    failed.finish(Err("l1\nl2\n\nl3\nl4\nl5\nl6\n".into()));
    assert_eq!(failed.card().title, "El commit falló");
    assert_eq!(failed.card().body, "l3\nl4\nl5\nl6");
}

#[test]
fn last_lines_keeps_the_tail() {
    assert_eq!(last_lines("a\n\nb\nc\n", 2), "b\nc");
    assert_eq!(last_lines("a", 4), "a");
}

#[test]
fn one_file_and_nothing_left_out_read_in_the_singular() {
    let totals = Totals {
        files: 1,
        add: 1,
        del: 0,
    };
    let c = Commit::preview("m", "main", totals, 0);
    assert_eq!(c.card().title, "Commit de 1 archivo en main");
    assert_eq!(c.card().body, "1 archivo, 1 línea añadida y 0 quitadas.");
}
