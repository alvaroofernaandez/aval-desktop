//! Host cases for Skills y herramientas (#51): what the page reads when it opens (reads only,
//! never a write or a probe), its error state and Reintentar.

use super::hub::reads;
use super::*;
use aval_desktop::features::hub::runner::{Job, Mode, Runner};
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_skills::{Cost, SkillState};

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
    // The sheet reads as it is built and again once it knows the space's folder.
    assert_eq!(jobs.len(), 4);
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
    let (run, jobs) = fake(SKILLS, MCP, 4);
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
