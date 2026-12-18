//! Host cases for Notes y lecciones (#50): the notes it reads when it opens, grouped by
//! kind, and its error and "needs a newer core" states.

use super::hub::reads;
use super::*;
use aval_desktop::features::hub::notes::NotesReads;
use aval_desktop::features::hub::runner::{Job, Mode, Runner};
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_notes::{Kind, Lesson, Note, Notes, Verdict};
use aval_desktop_core::hub_run::Outcome;

pub(super) fn lesson(name: &str) -> Lesson {
    Lesson {
        name: name.into(),
        paths: vec![],
        commands: vec!["git push".into()],
        body: "Never push to main.".into(),
    }
}

pub(super) fn note(date: &str, kind: Kind, text: &str) -> Note {
    Note {
        date: date.into(),
        kind,
        text: text.into(),
        evidence: None,
    }
}

/// Fake reads that count each call; the notes read fails `fail` times first.
pub(super) fn fake(notes: Vec<Note>, fail: usize) -> (NotesReads, Arc<Mutex<usize>>) {
    let calls = Arc::new(Mutex::new(0));
    let (seen, left) = (calls.clone(), Arc::new(Mutex::new(fail)));
    let reads = NotesReads {
        notes: Arc::new(move || {
            *seen.lock().unwrap() += 1;
            let mut left = left.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                return Err("boom".into());
            }
            Ok(Some(Notes {
                notes: notes.clone(),
            }))
        }),
        lessons: Arc::new(|| Ok(Some(vec![lesson("git-push"), lesson("lock")]))),
    };
    (reads, calls)
}

pub(super) fn open_page(
    notes_reads: NotesReads,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_notes_reads(notes_reads);
    });
    act(&mut cx, window, "hub.open_notes");
    cx.run_until_parked();
    (cx, window, frame)
}

fn shown(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Load<Notes>> {
    frame.read_with(cx, |v, cx| v.hub_notes(cx))
}

/// The page reads `notes.ls` as it opens, and again each time it is shown.
pub fn notas_shows_the_notes_by_kind_and_reads_them_again_each_visit() {
    let all = vec![
        note("2026-12-05", Kind::Gotcha, "old"),
        note("2026-12-08", Kind::Gotcha, "new"),
    ];
    let (notes_reads, calls) = fake(all.clone(), 0);
    let (mut cx, window, frame) = open_page(notes_reads);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_page(cx)),
        Some(Page::Notes)
    );
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(Notes { notes: all })));
    act(&mut cx, window, "hub.open_overview");
    act(&mut cx, window, "hub.open_notes");
    assert_eq!(*calls.lock().unwrap(), 2, "read again on the second visit");
}

/// A failed read says so and Reintentar reads it again.
pub fn a_failed_notes_read_says_so_and_retry_reads_it_again() {
    let (notes_reads, calls) = fake(vec![], 1);
    let (mut cx, _, frame) = open_page(notes_reads);
    assert_eq!(shown(&frame, &cx), Some(Load::Failed("boom".into())));
    frame.update(&mut cx, |v, cx| v.hub_retry_notes(cx));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(Notes::default())));
    assert_eq!(*calls.lock().unwrap(), 2);
}

/// A core without `notes.ls` says it needs a newer one.
pub fn a_core_without_notes_ls_says_it_needs_a_newer_one() {
    let (mut notes_reads, _) = fake(vec![], 0);
    notes_reads.notes = Arc::new(|| Ok(None));
    let (cx, _, frame) = open_page(notes_reads);
    assert_eq!(shown(&frame, &cx), Some(Load::Unsupported));
}

/// The page with a fake runner: `notes add` ends with `code` and `err`, `lesson test`
/// says it fires, `insights --propose` proposes two.
struct Rig {
    cx: VisualTestAppContext,
    frame: Entity<FrameView>,
    /// Every job the page ran.
    jobs: Arc<Mutex<Vec<Job>>>,
    /// The payload file `lesson test` was given, read as the job ran.
    payloads: Arc<Mutex<Vec<String>>>,
    reads: Arc<Mutex<usize>>,
    /// What `insights --propose` prints.
    proposal: Arc<Mutex<&'static str>>,
}

fn with_runner(code: i32, err: &'static str) -> Rig {
    let (notes_reads, reads_seen) = fake(vec![], 0);
    let jobs = Arc::<Mutex<Vec<Job>>>::default();
    let payloads = Arc::<Mutex<Vec<String>>>::default();
    let (seen, files) = (Arc::clone(&jobs), payloads.clone());
    let proposal = Arc::new(Mutex::new("proposed 2 lesson(s) in /x\n"));
    let said = proposal.clone();
    let run: Runner = Arc::new(move |job| {
        let (code, stdout, stderr) = match job.args[0].as_str() {
            "insights" => (0, *said.lock().unwrap(), ""),
            "lesson" => (1, "fires  git push\n1 fire, 0 quiet\n", ""),
            _ => (code, "", err),
        };
        seen.lock().unwrap().push(job.clone());
        if job.args[0] == "lesson" {
            let file = std::fs::read_to_string(&job.args[4]).unwrap_or_default();
            files.lock().unwrap().push(file);
        }
        Outcome {
            code: Some(code),
            stdout: stdout.into(),
            stderr: stderr.into(),
        }
    });
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_notes_reads(notes_reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_notes");
    cx.run_until_parked();
    Rig {
        cx,
        frame,
        jobs,
        payloads,
        reads: reads_seen,
        proposal,
    }
}

/// Probar writes the typed command as a PreToolUse payload and shows the CLI's verdict.
pub fn probar_gives_the_cli_a_payload_and_shows_its_verdict() {
    let Rig {
        mut cx,
        frame,
        jobs,
        payloads,
        ..
    } = with_runner(0, "");
    frame.update(&mut cx, |v, cx| {
        v.hub_test_lesson("git-push", "git push origin main", cx)
    });
    cx.run_until_parked();
    let jobs = jobs.lock().unwrap();
    assert_eq!(
        jobs[0].args[..4],
        ["lesson", "test", "git-push", "--payload"]
    );
    let payload: serde_json::Value = serde_json::from_str(&payloads.lock().unwrap()[0]).unwrap();
    assert_eq!(
        payload,
        serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "git push origin main"}})
    );
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_lesson_verdict(cx)),
        Some(Verdict::Fires)
    );
}

/// Opening the page runs no `insights`: `--propose` writes a patch. Revisar runs it, in the
/// space folder, then opens the Insights dialog with what it proposed, in that folder too.
pub fn revisar_proposes_only_when_pressed_and_opens_insights_in_the_folder() {
    let Rig {
        mut cx,
        frame,
        jobs,
        ..
    } = with_runner(0, "");
    assert!(
        jobs.lock().unwrap().is_empty(),
        "opening the page must not run the CLI"
    );
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/space"), cx)
    });
    let folder = frame.read_with(&cx, |v, cx| v.hub_folder(cx));
    assert_eq!(folder, Some("/space".into()));
    frame.update(&mut cx, |v, cx| v.hub_review_lessons(cx));
    cx.run_until_parked();
    let propose = jobs.lock().unwrap()[0].clone();
    assert_eq!(propose.args, ["insights", "--propose"]);
    assert_eq!(propose.cwd, folder);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_dialog(cx)),
        Some((
            aval_desktop::features::hub::maintenance::Kind::Lessons,
            aval_desktop_core::hub_run::Phase::Preview
        ))
    );
    assert_eq!(frame.read_with(&cx, |v, cx| v.hub_dialog_cwd(cx)), folder);
}

/// With nothing to propose Revisar opens no dialog and says so.
pub fn revisar_with_nothing_proposed_opens_no_dialog() {
    let Rig {
        mut cx,
        frame,
        proposal,
        ..
    } = with_runner(0, "");
    *proposal.lock().unwrap() = "not enough evidence to propose a lesson\n";
    frame.update(&mut cx, |v, cx| v.hub_review_lessons(cx));
    cx.run_until_parked();
    assert_eq!(frame.read_with(&cx, |v, cx| v.hub_proposed(cx)), Some(0));
    assert_eq!(frame.read_with(&cx, |v, cx| v.hub_dialog(cx)), None);
}

/// Añadir runs `aval notes add KIND TEXT` in the Plain runner; exit 0 reads the notes again.
pub fn anadir_runs_notes_add_in_the_folder_and_reads_the_notes_again() {
    let Rig {
        mut cx,
        frame,
        jobs,
        reads: calls,
        ..
    } = with_runner(0, "");
    frame.update(&mut cx, |v, cx| {
        v.hub_notes_add(Kind::Gotcha, "  the lock is per-user  ", cx)
    });
    cx.run_until_parked();
    let jobs = jobs.lock().unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(
        jobs[0].args,
        ["notes", "add", "gotcha", "the lock is per-user"]
    );
    assert_eq!(jobs[0].mode, Mode::Plain);
    assert_eq!(*calls.lock().unwrap(), 2, "read again after it saved");
    assert_eq!(frame.read_with(&cx, |v, cx| v.hub_notes_error(cx)), None);
}

/// Text that looks like a credential never reaches the CLI.
pub fn a_secret_looking_note_runs_nothing_and_says_why() {
    let Rig {
        mut cx,
        frame,
        jobs,
        reads: calls,
        ..
    } = with_runner(0, "");
    frame.update(&mut cx, |v, cx| {
        v.hub_notes_add(Kind::Next, "password=hunter2hunter2", cx)
    });
    cx.run_until_parked();
    assert!(jobs.lock().unwrap().is_empty());
    assert_eq!(*calls.lock().unwrap(), 1);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_notes_error(cx)),
        Some(aval_desktop_core::i18n::t("hub.notes.secret"))
    );
}

/// When the CLI refuses, its message shows and the read is not repeated.
pub fn a_refused_note_shows_the_cli_message_and_keeps_the_text() {
    let Rig {
        mut cx,
        frame,
        jobs,
        reads: calls,
        ..
    } = with_runner(1, "error: nope\n");
    frame.update(&mut cx, |v, cx| v.hub_notes_add(Kind::Next, "go on", cx));
    cx.run_until_parked();
    assert_eq!(jobs.lock().unwrap().len(), 1);
    assert_eq!(*calls.lock().unwrap(), 1);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_notes_error(cx)),
        Some("error: nope".to_string())
    );
}

/// The lessons are read with the notes; one click opens a lesson and another closes it.
pub fn lecciones_lists_the_lessons_and_a_click_opens_one() {
    let (notes_reads, _) = fake(vec![], 0);
    let (mut cx, _, frame) = open_page(notes_reads);
    let names =
        |cx: &VisualTestAppContext| match frame.read_with(cx, |v, cx| v.hub_notes_lessons(cx)) {
            Some(Load::Ready(l)) => l.into_iter().map(|l| l.name).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
    assert_eq!(names(&cx), ["git-push", "lock"]);
    let open = |cx: &VisualTestAppContext| frame.read_with(cx, |v, cx| v.hub_open_lesson(cx));
    assert_eq!(open(&cx), None);
    frame.update(&mut cx, |v, cx| v.hub_toggle_lesson("lock", cx));
    assert_eq!(open(&cx), Some("lock".to_string()));
    frame.update(&mut cx, |v, cx| v.hub_toggle_lesson("lock", cx));
    assert_eq!(open(&cx), None);
}

/// A lessons read that fails shows in the lessons only; the notes stay.
pub fn a_failed_lessons_read_leaves_the_notes_alone() {
    let (mut notes_reads, _) = fake(vec![], 0);
    notes_reads.lessons = Arc::new(|| Err("boom".into()));
    let (cx, _, frame) = open_page(notes_reads);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_notes_lessons(cx)),
        Some(Load::Failed("boom".into()))
    );
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(Notes::default())));
}
