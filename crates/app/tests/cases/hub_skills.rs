//! Host cases for Skills y herramientas (#51): what the page reads when it opens (reads only,
//! never a write or a probe), its error state and Reintentar.

use super::hub::reads;
use super::*;
use aval_desktop::features::hub::runner::{Job, Mode, Runner};
use aval_desktop::features::hub::skills::{Probe, Receipt};
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_skills::{Cost, SkillState};
use aval_desktop_core::hub_skills::{Target, read_mcp_args, toggle_args};
use aval_desktop_core::i18n::t;

const SKILLS: &str = r#"{"window_days":30,"total_tokens":212,"skills":[
  {"name":"aval-tdd","scope":"global","state":"on","path":"~/.claude/skills/aval-tdd","chars":600,"tokens":212,"calls":63},
  {"name":"old","scope":"plugin","state":"off","path":"p","chars":1,"tokens":70,"calls":0}]}"#;

const MCP: &str = r#"{"window_days":30,"tokens_are":"estimate","servers":[
  {"name":"github","scope":"user","transport":"http","enabled":true,"cost":{"status":"ok","tokens":3890,"tools":26},"calls_30d":9},
  {"name":"claude.ai Gmail","scope":"connector","transport":"claude.ai","enabled":true,"cost":{"status":"no data","tokens":0,"tools":0},"calls_30d":3}],
  "recommend":[]}"#;

type Jobs = Arc<Mutex<Vec<Job>>>;

/// A runner that answers `aval skills` and `aval mcp` reads; the first `fail` calls exit 1.
fn fake(skills: &'static str, mcp: &'static str, fail: usize) -> (Runner, Jobs) {
    let jobs: Jobs = Arc::default();
    let (seen, left) = (jobs.clone(), Arc::new(Mutex::new(fail)));
    let run: Runner = Arc::new(move |job| {
        seen.lock().unwrap().push(job.clone());
        let mut left = left.lock().unwrap();
        if *left > 0 {
            *left -= 1;
            return Outcome {
                code: Some(1),
                stdout: String::new(),
                stderr: "boom".into(),
            };
        }
        let out = if job.args[0] == "skills" { skills } else { mcp };
        Outcome {
            code: Some(0),
            stdout: out.into(),
            stderr: String::new(),
        }
    });
    (run, jobs)
}

fn open_page(
    run: Runner,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_skills");
    cx.run_until_parked();
    (cx, window, frame)
}

/// Opening reads both lists and runs nothing that writes: no off, no on, no `--probe`.
pub fn opening_reads_both_lists_and_writes_nothing() {
    let (run, jobs) = fake(SKILLS, MCP, 0);
    let (cx, _, frame) = open_page(run);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_page(cx)),
        Some(Page::Skills)
    );
    let (skills, tools) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    let Load::Ready(skills) = skills else {
        panic!("skills not read: {skills:?}");
    };
    assert_eq!(skills.skills.len(), 2);
    assert_eq!(skills.skills[1].state, SkillState::Off);
    let Load::Ready(tools) = tools else {
        panic!("tools not read: {tools:?}");
    };
    assert_eq!(
        tools.servers[0].cost,
        Cost::Known {
            tokens: 3890,
            tools: 26
        }
    );
    let jobs = jobs.lock().unwrap();
    // One read per list, run once the sheet knows the space's folder.
    assert_eq!(jobs.len(), 2);
    for job in jobs.iter() {
        assert_eq!(job.mode, Mode::Plain);
        let writes = job
            .args
            .iter()
            .any(|a| a == "off" || a == "on" || a == "--probe");
        assert!(!writes, "opening ran {:?}", job.args);
    }
}

/// A read that exits 1 says so, Reintentar reads again in the space's folder, and a list
/// that is empty is an empty list.
pub fn a_failed_read_retries_and_an_empty_list_is_empty() {
    let (run, jobs) = fake(SKILLS, MCP, 2);
    let (mut cx, _, frame) = open_page(run);
    let (skills, tools) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    assert_eq!(skills, Load::Failed("boom".into()));
    assert_eq!(tools, Load::Failed("boom".into()));
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/r"), cx);
        v.hub_retry_skills(cx);
    });
    cx.run_until_parked();
    let (skills, tools) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    assert!(matches!(skills, Load::Ready(_)) && matches!(tools, Load::Ready(_)));
    let last = jobs.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last.cwd.as_deref(), Some(std::path::Path::new("/r")));

    let (run, _) = fake(r#"{"skills":[]}"#, r#"{"servers":[]}"#, 0);
    let (cx, _, frame) = open_page(run);
    let (skills, tools) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    assert!(matches!(skills, Load::Ready(s) if s.skills.is_empty()));
    assert!(matches!(tools, Load::Ready(t) if t.servers.is_empty()));
}

const MCP_PROBED: &str = r#"{"window_days":30,"tokens_are":"estimate","servers":[
  {"name":"github","scope":"user","transport":"http","enabled":true,"cost":{"status":"ok","tokens":3890,"tools":26},"calls_30d":9},
  {"name":"fetch","scope":"local","transport":"stdio","enabled":true,"cost":{"status":"ok","tokens":620,"tools":1},"calls_30d":0},
  {"name":"claude.ai Gmail","scope":"connector","transport":"claude.ai","enabled":true,"cost":{"status":"no data","tokens":0,"tools":0},"calls_30d":3}],
  "recommend":["fetch"]}"#;

/// A runner for the whole page: reads answer the samples, a probe answers `probe` (a failure
/// when none), a write exits `write`.
fn page_runner(write: i32, probe: Option<&'static str>) -> (Runner, Jobs) {
    let jobs: Jobs = Arc::default();
    let seen = jobs.clone();
    let run: Runner = Arc::new(move |job| {
        seen.lock().unwrap().push(job.clone());
        let ok = |out: &str| Outcome {
            code: Some(0),
            stdout: out.into(),
            stderr: String::new(),
        };
        match (job.mode, job.args[0].as_str()) {
            (Mode::Tty, _) => Outcome {
                code: Some(write),
                stdout: "boom".into(),
                stderr: String::new(),
            },
            (_, "skills") => ok(SKILLS),
            _ if job.args.iter().any(|a| a == "--probe") => match probe {
                Some(out) => ok(out),
                None => Outcome {
                    code: Some(1),
                    stdout: String::new(),
                    stderr: "probe failed".into(),
                },
            },
            _ => ok(MCP),
        }
    });
    (run, jobs)
}

fn writes(jobs: &Jobs) -> Vec<Job> {
    let all = jobs.lock().unwrap();
    all.iter()
        .filter(|j| j.mode == Mode::Tty)
        .cloned()
        .collect()
}

fn page_in_folder(
    write: i32,
    probe: Option<&'static str>,
) -> (VisualTestAppContext, Entity<FrameView>, Jobs) {
    let (run, jobs) = page_runner(write, probe);
    let (mut cx, _, frame) = open_page(run);
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/r"), cx)
    });
    (cx, frame, jobs)
}

fn state(
    frame: &Entity<FrameView>,
    cx: &VisualTestAppContext,
) -> (Option<Target>, Option<Receipt>, Probe) {
    frame.read_with(cx, |v, cx| v.hub_skill_state(cx)).unwrap()
}

/// A switch off opens the preview and writes nothing; confirm runs the CLI in the folder and
/// reads again; Cancelar writes nothing.
pub fn a_toggle_previews_then_runs_the_cli_after_confirm_and_reads_again() {
    let (mut cx, frame, jobs) = page_in_folder(0, None);
    let tdd = Target::Skill("aval-tdd".into());
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(tdd.clone(), cx));
    assert_eq!(state(&frame, &cx).0, Some(tdd.clone()));
    assert!(writes(&jobs).is_empty(), "the preview writes nothing");
    frame.update(&mut cx, |v, cx| v.hub_skill_cancel(cx));
    assert_eq!(state(&frame, &cx).0, None);
    assert!(writes(&jobs).is_empty());

    let reads_before = jobs.lock().unwrap().len();
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(tdd, cx));
    frame.update(&mut cx, |v, cx| v.hub_skill_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        writes(&jobs),
        [Job::tty(toggle_args(&Target::Skill("aval-tdd".into()), true)).cwd("/r")]
    );
    assert_eq!(
        jobs.lock().unwrap().len(),
        reads_before + 3,
        "write, then both reads"
    );
    let (pending, receipt, _) = state(&frame, &cx);
    assert_eq!(pending, None);
    assert!(receipt.is_some_and(|r| r.ok));
}

/// A tool says to restart Claude Code; switching one on shows the preview first; a connector is
/// locked; a failed write says so and reads nothing again.
pub fn a_tool_asks_for_a_restart_a_skill_off_previews_before_turning_on_and_a_connector_is_locked()
{
    let (mut cx, frame, jobs) = page_in_folder(0, None);
    let github = Target::Tool("github".into());
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(github, cx));
    frame.update(&mut cx, |v, cx| v.hub_skill_confirm(cx));
    cx.run_until_parked();
    let receipt = state(&frame, &cx).1.unwrap();
    assert!(receipt.ok && receipt.text.contains(&t("hub.skills.restart")));

    let old = Target::Skill("old".into());
    let before = writes(&jobs).len();
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(old.clone(), cx));
    assert_eq!(state(&frame, &cx).0, Some(old.clone()), "on asks first");
    assert_eq!(writes(&jobs).len(), before, "the preview writes nothing");
    frame.update(&mut cx, |v, cx| v.hub_skill_confirm(cx));
    cx.run_until_parked();
    assert_eq!(state(&frame, &cx).0, None);
    assert_eq!(
        writes(&jobs).last(),
        Some(&Job::tty(toggle_args(&old, false)).cwd("/r"))
    );

    let before = writes(&jobs).len();
    let gmail = Target::Tool("claude.ai Gmail".into());
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(gmail, cx));
    cx.run_until_parked();
    assert_eq!(writes(&jobs).len(), before);
    assert_eq!(state(&frame, &cx).2, Probe::Idle);
    assert!(state(&frame, &cx).1.is_some_and(|r| !r.ok));
}

/// A write that exits 1 says so and does not read again.
pub fn a_failed_write_says_so_and_reads_nothing_again() {
    let (mut cx, frame, jobs) = page_in_folder(1, None);
    let reads = jobs.lock().unwrap().len();
    let tdd = Target::Skill("aval-tdd".into());
    frame.update(&mut cx, |v, cx| v.hub_skill_toggle(tdd, cx));
    frame.update(&mut cx, |v, cx| v.hub_skill_confirm(cx));
    cx.run_until_parked();
    assert!(state(&frame, &cx).1.is_some_and(|r| !r.ok));
    assert_eq!(jobs.lock().unwrap().len(), reads + 1, "only the write ran");
}

/// Comprobar costes runs `aval mcp --probe` as a Plain read and updates the costs.
pub fn comprobar_costes_runs_the_probe_and_updates_the_table() {
    let (mut cx, frame, jobs) = page_in_folder(0, Some(MCP_PROBED));
    frame.update(&mut cx, |v, cx| v.hub_probe_costs(cx));
    cx.run_until_parked();
    let probe = jobs.lock().unwrap().last().cloned().unwrap();
    assert_eq!((probe.mode, probe.args), (Mode::Plain, read_mcp_args(true)));
    let (_, tools) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    let Load::Ready(tools) = tools else {
        panic!("tools: {tools:?}");
    };
    assert_eq!(tools.servers[1].name, "fetch");
    assert_eq!(state(&frame, &cx).2, Probe::Done);
}

/// A probe that fails keeps the table it had and says so.
pub fn a_failed_probe_keeps_the_table_and_shows_a_warning() {
    let (mut cx, frame, _) = page_in_folder(0, None);
    let (_, before) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    frame.update(&mut cx, |v, cx| v.hub_probe_costs(cx));
    cx.run_until_parked();
    let (_, after) = frame.read_with(&cx, |v, cx| v.hub_skills(cx)).unwrap();
    assert_eq!(after, before);
    assert_eq!(state(&frame, &cx).2, Probe::Failed);
}
