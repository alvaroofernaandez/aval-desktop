use aval_desktop_core::conversation::command::{Command, MAX_LINES, Phase};

fn card() -> Command {
    Command::new("t1", "cargo test", "/work", 1_000)
}

#[test]
fn it_works_until_the_exit_arrives_and_then_it_is_done_or_failed() {
    let mut c = card();
    assert_eq!(
        (c.phase(), c.status()),
        (Phase::Working, "Trabajando".into())
    );
    c.finish(0, 1_410);
    assert_eq!((c.phase(), c.status()), (Phase::Done, "Terminado".into()));
    assert_eq!(c.exit_text(), None);
    let mut c = card();
    c.finish(101, 3_300);
    assert_eq!((c.phase(), c.status()), (Phase::Failed, "Falló".into()));
    assert_eq!(c.exit_text().as_deref(), Some("código de salida 101"));
}

#[test]
fn the_time_is_the_clock_passed_in_then_the_time_it_took() {
    let mut c = card();
    assert_eq!(c.seconds(4_100), "3,1 s");
    assert_eq!(c.seconds(1_000), "0,00 s");
    c.finish(0, 1_410);
    assert_eq!(c.seconds(99_000), "0,41 s");
    let mut c = card();
    c.finish(101, 3_300);
    assert_eq!(c.seconds(99_000), "2,3 s");
}

#[test]
fn output_shows_its_last_lines_as_plain_text() {
    let mut c = card();
    c.feed(b"one\ntwo");
    c.feed(b"\n\x1b[32m   Checking\x1b[0m x\n");
    assert_eq!(c.lines(), ["one", "two", "   Checking x"]);
    for n in 0..20 {
        c.feed(format!("line {n}\n").as_bytes());
    }
    let lines = c.lines();
    assert_eq!(lines.len(), MAX_LINES);
    assert_eq!(lines.last().map(String::as_str), Some("line 19"));
}

#[test]
fn a_carriage_return_overwrites_the_line_and_a_split_character_survives() {
    let mut c = card();
    c.feed(b"10%\r50%\r100%\n");
    let bytes = "año".as_bytes();
    c.feed(&bytes[..2]);
    c.feed(&bytes[2..]);
    assert_eq!(c.lines(), ["100%", "año"]);
}

#[test]
fn the_output_kept_is_bounded() {
    let mut c = card();
    for _ in 0..10_000 {
        c.feed(b"0123456789abcdef0123456789abcdef\n");
    }
    assert!(c.kept() <= 16 * 1024);
}

use aval_desktop_core::conversation::{Item, Transcript};

fn cards(t: &Transcript) -> Vec<&Command> {
    t.items()
        .iter()
        .filter_map(|i| match i {
            Item::Command(c) => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn the_transcript_keeps_a_card_per_terminal_and_feeds_the_right_one() {
    let mut t = Transcript::default();
    t.command_started("a", "ls", "/w", 0);
    t.command_started("b", "make", "/w", 5);
    t.command_output("a", b"x\n");
    t.command_output("b", b"y\n");
    t.command_output("zz", b"lost\n");
    assert!(t.commands_working());
    t.command_exited("a", 0, 10);
    t.command_exited("b", 2, 20);
    assert!(!t.commands_working());
    let c = cards(&t);
    assert_eq!(c[0].lines(), ["x"]);
    assert_eq!(
        (c[1].lines(), c[1].phase()),
        (vec!["y".to_string()], Phase::Failed)
    );
}

#[test]
fn a_stopped_card_is_not_working_and_a_late_exit_still_wins() {
    let mut t = Transcript::default();
    t.command_started("a", "sleep", "/w", 0);
    t.command_stopped("a", 2_000);
    assert!(!t.commands_working());
    let c = cards(&t)[0].clone();
    assert_eq!((c.phase(), c.status()), (Phase::Stopped, "Detenido".into()));
    assert_eq!(c.seconds(99_000), "2,0 s");
    assert_eq!(c.exit_text(), None);
    t.command_exited("a", 137, 3_000);
    assert_eq!(cards(&t)[0].phase(), Phase::Failed);
}

#[test]
fn the_agent_exiting_stops_every_working_card_but_not_the_finished_ones() {
    let mut t = Transcript::default();
    t.command_started("a", "sleep", "/w", 0);
    t.command_started("b", "ls", "/w", 0);
    t.command_exited("b", 0, 10);
    t.exited("Claude Code", 5_000);
    assert!(!t.commands_working());
    let c = cards(&t);
    assert_eq!((c[0].phase(), c[1].phase()), (Phase::Stopped, Phase::Done));
}
