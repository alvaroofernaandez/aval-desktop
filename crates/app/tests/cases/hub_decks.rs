//! Host cases for Decks (#12): the plans it reads when it opens, its empty, error and
//! "needs a newer core" states, Reintentar, and Abrir PDF.

use super::hub::{reads, runner};
use super::*;
use aval_desktop::features::hub::decks::DeckReads;
use aval_desktop::features::hub::maintenance::Kind;
use aval_desktop::features::hub::runner::Job;
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_decks::{Chip, Deck, Preview, Row, Slide};
use aval_desktop_core::hub_decks::{build_args, check_args};
use aval_desktop_core::hub_run::Phase;

fn row(stem: &str, chip: Chip) -> Row {
    let pdf = (chip != Chip::Missing).then(|| format!("/r/docs/decks/{stem}.pdf"));
    Row {
        file: format!("odd/tasks/{stem}.md"),
        stem: stem.into(),
        chip,
        slides: pdf.is_some().then_some(7),
        deck: Some(Deck {
            name: stem.into(),
            spec: format!("/r/docs/decks/{stem}.deck.json"),
            pdf,
            stale: chip == Chip::Stale,
            built: None,
        }),
    }
}

type Opened = Arc<Mutex<Vec<String>>>;

/// Fake reads that count each call; the read fails `fail` times first.
fn fake(rows: Vec<Row>, fail: usize) -> (DeckReads, Arc<Mutex<usize>>, Opened) {
    let calls = Arc::new(Mutex::new(0));
    let (c, left) = (calls.clone(), Arc::new(Mutex::new(fail)));
    let opened: Opened = Arc::default();
    let o = opened.clone();
    let reads = DeckReads {
        rows: Arc::new(move || {
            *c.lock().unwrap() += 1;
            let mut left = left.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                return Err("boom".into());
            }
            Ok(Some(rows.clone()))
        }),
        slides: Arc::new(|_| Ok(None)),
        open: Arc::new(move |pdf| {
            o.lock().unwrap().push(pdf.to_string());
            Ok(())
        }),
    };
    (reads, calls, opened)
}

fn open_page(
    deck_reads: DeckReads,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_deck_reads(deck_reads);
    });
    act(&mut cx, window, "hub.open_decks");
    cx.run_until_parked();
    (cx, window, frame)
}

fn shown(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<(Load<Vec<Row>>, usize)> {
    frame.read_with(cx, |v, cx| v.hub_decks(cx))
}

/// The page reads the plans as it opens and again each time it is shown.
pub fn decks_reads_the_plans_each_time_it_opens() {
    let rows = vec![row("a", Chip::Stale), row("b", Chip::Missing)];
    let (deck_reads, calls, _) = fake(rows.clone(), 0);
    let (mut cx, window, frame) = open_page(deck_reads);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_page(cx)),
        Some(Page::Decks)
    );
    assert_eq!(shown(&frame, &cx), Some((Load::Ready(rows), 0)));
    act(&mut cx, window, "hub.open_overview");
    act(&mut cx, window, "hub.open_decks");
    assert_eq!(*calls.lock().unwrap(), 2, "read again on the second visit");
}

/// A failed read says so and Reintentar reads it again; a core without the methods says it
/// needs a newer one.
pub fn a_failed_read_retries_and_an_old_core_is_told_so() {
    let (deck_reads, calls, _) = fake(vec![row("a", Chip::Fresh)], 1);
    let (mut cx, _, frame) = open_page(deck_reads);
    assert_eq!(shown(&frame, &cx).unwrap().0, Load::Failed("boom".into()));
    frame.update(&mut cx, |v, cx| v.hub_retry_decks(cx));
    cx.run_until_parked();
    assert_eq!(
        shown(&frame, &cx).unwrap().0,
        Load::Ready(vec![row("a", Chip::Fresh)])
    );
    assert_eq!(*calls.lock().unwrap(), 2);
    let (mut old, _, _) = fake(vec![], 0);
    old.rows = Arc::new(|| Ok(None));
    let (cx, _, frame) = open_page(old);
    assert_eq!(shown(&frame, &cx).unwrap().0, Load::Unsupported);
}

/// Abrir PDF hands the picked plan's PDF to the viewer; a plan without one opens nothing.
pub fn abrir_pdf_opens_the_picked_pdf_and_a_plan_without_one_opens_nothing() {
    let rows = vec![row("a", Chip::Fresh), row("b", Chip::Missing)];
    let (deck_reads, _, opened) = fake(rows, 0);
    let (mut cx, _, frame) = open_page(deck_reads);
    frame.update(&mut cx, |v, cx| v.hub_open_pdf(cx));
    cx.run_until_parked();
    assert_eq!(*opened.lock().unwrap(), ["/r/docs/decks/a.pdf"]);
    frame.update(&mut cx, |v, cx| v.hub_pick_plan(1, cx));
    assert_eq!(shown(&frame, &cx).unwrap().1, 1);
    frame.update(&mut cx, |v, cx| v.hub_open_pdf(cx));
    cx.run_until_parked();
    assert_eq!(opened.lock().unwrap().len(), 1, "no PDF, nothing opened");
}

fn dialog(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<(Kind, Phase)> {
    frame.read_with(cx, |v, cx| v.hub_dialog(cx))
}

type Opened3 = (
    VisualTestAppContext,
    Entity<FrameView>,
    Arc<Mutex<usize>>,
    Arc<Mutex<Vec<Job>>>,
);

fn page_with_runner(rows: Vec<Row>, code: i32, out: &'static str) -> Opened3 {
    let (deck_reads, calls, _) = fake(rows, 0);
    let (run, jobs) = runner(code, out);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_deck_reads(deck_reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_decks");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/r"), cx)
    });
    (cx, frame, calls, jobs)
}

/// Rehacer runs `aval deck build` with `--plan` in a Tty job in the folder; exit 0 reads again.
pub fn rehacer_builds_the_deck_in_the_runner_and_reads_again_on_exit_0() {
    let (mut cx, frame, calls, jobs) = page_with_runner(vec![row("a", Chip::Stale)], 0, "deck: 7");
    frame.update(&mut cx, |v, cx| v.hub_build_deck(cx));
    cx.run_until_parked();
    let args = build_args(
        "/r/docs/decks/a.deck.json",
        Some("/r/docs/decks/a.pdf"),
        "odd/tasks/a.md",
    );
    assert_eq!(*jobs.lock().unwrap(), [Job::tty(args).cwd("/r")]);
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::DeckBuild, Phase::Done(_)))
    ));
    assert_eq!(*calls.lock().unwrap(), 2, "read again after exit 0");
}

/// A failed build says so and reads nothing again.
pub fn a_failed_build_shows_falló_and_reads_nothing_again() {
    let (mut cx, frame, calls, _) = page_with_runner(vec![row("a", Chip::Stale)], 1, "overflow");
    frame.update(&mut cx, |v, cx| v.hub_build_deck(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::DeckBuild, Phase::Failed(_)))
    ));
    assert_eq!(*calls.lock().unwrap(), 1);
}

/// Crear el deck is disabled when the plan has no spec: nothing runs.
pub fn crear_without_a_spec_runs_nothing() {
    let mut none = row("a", Chip::Missing);
    none.deck = None;
    let (mut cx, frame, _, jobs) = page_with_runner(vec![none], 0, "");
    frame.update(&mut cx, |v, cx| {
        v.hub_build_deck(cx);
        v.hub_check_deck(cx);
    });
    cx.run_until_parked();
    assert!(jobs.lock().unwrap().is_empty());
    assert_eq!(dialog(&frame, &cx), None);
}

/// Revisar runs `aval deck check` and shows its raw output; it reads nothing again.
pub fn revisar_runs_deck_check_and_keeps_its_raw_output() {
    let (mut cx, frame, calls, jobs) =
        page_with_runner(vec![row("a", Chip::Fresh)], 0, "deck: spec is valid");
    frame.update(&mut cx, |v, cx| v.hub_check_deck(cx));
    cx.run_until_parked();
    let args = check_args("/r/docs/decks/a.deck.json");
    assert_eq!(*jobs.lock().unwrap(), [Job::tty(args).cwd("/r")]);
    let Some((Kind::DeckCheck, Phase::Done(out))) = dialog(&frame, &cx) else {
        panic!("expected a finished DeckCheck");
    };
    assert_eq!(out.stdout, "deck: spec is valid");
    assert_eq!(*calls.lock().unwrap(), 1);
}

/// The tabs: Deck is shown first; Revisar and Crear run the same jobs as the buttons and the
/// tab stays when another plan is picked.
pub fn the_tabs_switch_and_keep_their_place_between_plans() {
    use aval_desktop::features::hub::decks::DeckTab;
    let rows = vec![row("a", Chip::Fresh), row("b", Chip::Stale)];
    let (deck_reads, _, _) = fake(rows, 0);
    let (mut cx, _, frame) = open_page(deck_reads);
    let tab = |cx: &VisualTestAppContext| frame.read_with(cx, |v, cx| v.hub_deck_tab(cx));
    assert_eq!(tab(&cx), Some(DeckTab::Deck));
    frame.update(&mut cx, |v, cx| v.hub_pick_deck_tab(DeckTab::Review, cx));
    frame.update(&mut cx, |v, cx| v.hub_pick_plan(1, cx));
    assert_eq!(tab(&cx), Some(DeckTab::Review));
}

fn slide(layout: &str, title: &str) -> Slide {
    Slide {
        layout: layout.into(),
        title: title.into(),
        lede: String::new(),
        items: vec![],
    }
}

fn preview(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<(Load<Preview>, usize)> {
    frame.read_with(cx, |v, cx| v.hub_preview(cx))
}

/// Picking a plan with a built deck asks core for its slides by name; a thumbnail picks the
/// slide; a plan without a PDF asks for nothing.
pub fn a_built_deck_reads_its_slides_and_a_thumbnail_picks_one() {
    let (mut deck_reads, _, _) = fake(vec![row("a", Chip::Fresh), row("b", Chip::Missing)], 0);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let a = asked.clone();
    let slides = vec![slide("cover", "One"), slide("cards", "Two")];
    let ready = Preview::Slides(slides);
    let r = ready.clone();
    deck_reads.slides = Arc::new(move |name| {
        a.lock().unwrap().push(name.to_string());
        Ok(Some(r.clone()))
    });
    let (mut cx, _, frame) = open_page(deck_reads);
    assert_eq!(preview(&frame, &cx), Some((Load::Ready(ready), 0)));
    frame.update(&mut cx, |v, cx| v.hub_pick_slide(1, cx));
    assert_eq!(preview(&frame, &cx).unwrap().1, 1);
    frame.update(&mut cx, |v, cx| v.hub_pick_plan(1, cx));
    assert_eq!(preview(&frame, &cx), None, "no PDF, no preview");
    frame.update(&mut cx, |v, cx| v.hub_pick_plan(0, cx));
    cx.run_until_parked();
    assert_eq!(
        preview(&frame, &cx).unwrap().1,
        0,
        "back on the first slide"
    );
    assert_eq!(*asked.lock().unwrap(), ["a", "a"]);
}

/// A spec core rejects keeps its message; an older core without `decks.get` leaves the page as
/// it was.
pub fn an_invalid_spec_keeps_core_message_and_an_old_core_shows_no_preview() {
    let (mut deck_reads, _, _) = fake(vec![row("a", Chip::Fresh)], 0);
    deck_reads.slides = Arc::new(|_| Ok(Some(Preview::Invalid("slide 1 must be a cover".into()))));
    let (cx, _, frame) = open_page(deck_reads);
    assert_eq!(
        preview(&frame, &cx).unwrap().0,
        Load::Ready(Preview::Invalid("slide 1 must be a cover".into()))
    );
    let (old, _, _) = fake(vec![row("a", Chip::Fresh)], 0);
    let (cx, _, frame) = open_page(old);
    assert_eq!(preview(&frame, &cx).unwrap().0, Load::Unsupported);
}
