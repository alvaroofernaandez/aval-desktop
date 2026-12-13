#![cfg(target_os = "macos")]
//! The first-run welcome inside the window: it shows once, can be skipped,
//! saves the theme, runs real checks and opens the first space.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

use aval_desktop::features::app_life::guard::Guard;
use aval_desktop::features::onboarding::view::OnboardingEvent;
use aval_desktop::features::settings::store::Store;
use aval_desktop::features::workspace::commands::{self, Cmd, Reply};
use aval_desktop::features::workspace::frame::onboarding::Config;
use aval_desktop::features::workspace::frame::{FrameModel, FrameView};
use aval_desktop::features::workspace::link::Workspace;
use aval_desktop_core::onboarding::{CheckState, Project};
use aval_desktop_core::settings::{KeyStyle, Theme};
use aval_desktop_core::workspace::{Node, Space, State as WsState, Tab, Terminal, Tree};
use aval_desktop_protocol::fake::{FakeCore, Script};
use gpui::TestAppContext;

fn config(dir: &Path) -> Config {
    Config {
        settings: dir.join("desktop.toml"),
        socket: dir.join("core.sock"),
        home: dir.join("home"),
        aval_path: None,
        keys: KeyStyle::Standard,
        env: Some(HashMap::new()),
    }
}

fn frame(config: Option<Config>, guard: Guard) -> FrameView {
    let model = FrameModel::new(&Workspace::default(), None, None);
    let view = FrameView::new(model, Theme::Dark).with_guard(guard);
    match config {
        Some(config) => view.with_onboarding(config),
        None => view,
    }
}

fn seen(path: &Path) -> bool {
    Store::open(path).unwrap().settings().onboarding.seen
}

#[gpui::test]
fn first_run_shows_onboarding(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(config(dir.path())), Guard::default()));
    vcx.run_until_parked();
    assert!(view.read_with(vcx, |v, _| v.onboarding_open()));
}

#[gpui::test]
fn a_window_without_the_welcome_shows_none(cx: &mut TestAppContext) {
    let (view, vcx) = cx.add_window_view(|_, _| frame(None, Guard::default()));
    vcx.run_until_parked();
    assert!(!view.read_with(vcx, |v, _| v.onboarding_open()));
}

#[gpui::test]
fn seen_true_after_skip(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path());
    let file = cfg.settings.clone();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), Guard::default()));
    vcx.run_until_parked();
    assert!(!seen(&file));
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| w.skip(cx));
    vcx.run_until_parked();
    assert!(seen(&file));
    assert!(!view.read_with(vcx, |v, _| v.onboarding_open()));
}

#[gpui::test]
fn a_theme_pick_applies_to_the_window_and_persists(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path());
    let file = cfg.settings.clone();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| w.pick_theme(Theme::Light, cx));
    vcx.run_until_parked();
    assert_eq!(view.read_with(vcx, |v, _| v.theme), Theme::Light);
    assert_eq!(
        Store::open(&file).unwrap().settings().appearance.theme,
        Theme::Light
    );
}

#[gpui::test]
fn the_key_style_is_saved(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let cfg = config(dir.path());
    let file = cfg.settings.clone();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| w.pick_keys(KeyStyle::Vim, cx));
    vcx.run_until_parked();
    assert_eq!(
        Store::open(&file).unwrap().settings().keys.style,
        KeyStyle::Vim
    );
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    let status = Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(&path)
        .arg(format!("#!/bin/sh\n{body}\n"))
        .status()
        .unwrap();
    assert!(status.success());
    path
}

#[gpui::test]
fn the_checks_reflect_the_machine(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let hello = Script::parse(
        "hello",
        r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1}}}"#,
    )
    .unwrap();
    let core = FakeCore::serve(dir.path(), vec![hello]).unwrap();
    let mut cfg = config(dir.path());
    cfg.socket = core.socket().to_path_buf();
    cfg.aval_path = Some(aval);
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    for _ in 0..200 {
        if !welcome.read_with(vcx, |w, _| w.setup.checking) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        vcx.run_until_parked();
    }
    let check = welcome.read_with(vcx, |w, _| w.setup.check.clone());
    assert!(check.connected(), "{check:?}");
    core.finish().unwrap();
}

#[gpui::test]
fn a_missing_aval_leaves_continue_enabled(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = config(dir.path());
    cfg.aval_path = Some(dir.path().join("nope"));
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    for _ in 0..200 {
        if !welcome.read_with(vcx, |w, _| w.setup.checking) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        vcx.run_until_parked();
    }
    welcome.read_with(vcx, |w, _| {
        assert!(matches!(w.setup.check.rows[0], CheckState::Fail(_)));
        assert!(w.setup.can_continue());
    });
}

#[gpui::test]
fn open_space_creates_the_space_and_a_tab_in_the_folder(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = sent.clone();
    let replies = Mutex::new(VecDeque::from([
        Reply::Space("w2".into()),
        Reply::Tab("t2".into()),
    ]));
    let guard = Guard {
        caller: Some(commands::blocking(move |cmd| {
            log.lock().unwrap().push(cmd);
            replies.lock().unwrap().pop_front().unwrap_or(Reply::Done)
        })),
        ..Guard::default()
    };
    let cfg = config(dir.path());
    let file = cfg.settings.clone();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(cfg), guard));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| {
        w.setup.finish_checks(Default::default());
        w.setup.set_projects(vec![Project {
            name: "aval".into(),
            path: "/code/aval".into(),
            days: 3,
            dots: [false; 7],
        }]);
        cx.emit(OnboardingEvent::Open(w.setup.projects.first().cloned()));
    });
    for _ in 0..100 {
        vcx.run_until_parked();
        if sent.lock().unwrap().len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let calls = sent.lock().unwrap().clone();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(
        calls[0],
        Cmd::NewSpace {
            name: "aval".into()
        }
    );
    assert_eq!(
        calls[1],
        Cmd::NewTab {
            workspace: "w2".into(),
            cwd: "/code/aval".into(),
            size: None
        }
    );
    assert!(seen(&file));
}

fn space_of(id: &str, tab: &str) -> Space {
    let pane = format!("{tab}.pane");
    Space {
        id: id.into(),
        name: id.into(),
        tabs: vec![Tab {
            id: tab.into(),
            name: tab.into(),
            layout: Node::Pane { pane: pane.clone() },
            panes: BTreeMap::from([(
                pane,
                Terminal {
                    id: format!("{tab}.term"),
                    cwd: "/".into(),
                    command: vec!["zsh".into()],
                    state: WsState::Alive,
                    exit_code: 0,
                    parent_id: None,
                },
            )]),
        }],
    }
}

#[gpui::test]
fn the_space_onboarding_opens_becomes_the_active_one(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let dir = tempfile::tempdir().unwrap();
    let replies = Mutex::new(VecDeque::from([
        Reply::Space("w2".into()),
        Reply::Tab("t2".into()),
    ]));
    let done = Arc::new(Mutex::new(0));
    let count = done.clone();
    let guard = Guard {
        caller: Some(commands::blocking(move |_| {
            *count.lock().unwrap() += 1;
            replies.lock().unwrap().pop_front().unwrap_or(Reply::Done)
        })),
        ..Guard::default()
    };
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(config(dir.path())), guard));
    vcx.run_until_parked();
    // Core's model.changed beat the reply: the tree already holds the new space.
    view.update(vcx, |v, cx| {
        let ws = Workspace {
            tree: Tree::from_model(vec![space_of("w1", "t1"), space_of("w2", "t2")]),
            ..Workspace::default()
        };
        v.set_workspace(ws, cx);
    });
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| {
        w.setup.finish_checks(Default::default());
        w.setup.set_projects(vec![Project {
            name: "aval".into(),
            path: "/code/aval".into(),
            days: 3,
            dots: [false; 7],
        }]);
        cx.emit(OnboardingEvent::Open(w.setup.projects.first().cloned()));
    });
    for _ in 0..100 {
        vcx.run_until_parked();
        if *done.lock().unwrap() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    vcx.run_until_parked();
    let (space, tab) = view.read_with(vcx, |v, _| (v.model.space.clone(), v.model.tab.clone()));
    assert_eq!((space.as_deref(), tab.as_deref()), (Some("w2"), Some("t2")));
}

fn mounted_with(cx: &mut TestAppContext, reduce: bool) -> bool {
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        let motion = aval_desktop_core::settings::Motion {
            reduce: if reduce {
                aval_desktop_core::settings::ReduceMotion::Always
            } else {
                aval_desktop_core::settings::ReduceMotion::Never
            },
            ..Default::default()
        };
        aval_desktop::theme::motion::Prefs::apply(&motion, cx);
    });
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(config(dir.path())), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.read_with(vcx, |w, _| w.setup.intro)
}

#[gpui::test]
fn reduced_motion_skips_intro(cx: &mut TestAppContext) {
    assert!(!mounted_with(cx, true), "reduce motion opens on the setup");
}

#[gpui::test]
fn the_intro_plays_when_motion_is_allowed(cx: &mut TestAppContext) {
    assert!(mounted_with(cx, false));
}

#[gpui::test]
fn the_palette_action_reopens_the_welcome_after_it_was_seen(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (view, vcx) = cx.add_window_view(|_, _| frame(Some(config(dir.path())), Guard::default()));
    vcx.run_until_parked();
    let welcome = view.read_with(vcx, |v, _| v.onboarding_view()).unwrap();
    welcome.update(vcx, |w, cx| w.skip(cx));
    vcx.run_until_parked();
    assert!(!view.read_with(vcx, |v, _| v.onboarding_open()));
    view.update_in(vcx, |v, window, cx| v.act("onboarding.open", window, cx));
    vcx.run_until_parked();
    assert!(view.read_with(vcx, |v, _| v.onboarding_open()));
}
