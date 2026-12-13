//! Reading a folder's plan: the file choice, the runs, empty and unreadable
//! files. No window.

use std::fs;
use std::path::Path;

use aval_desktop::features::plan::load::{Shown, find_root, load};
use aval_desktop_core::plan::{RunState, Status};

fn repo(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let tasks = dir.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    for (name, text) in files {
        fs::write(tasks.join(name), text).unwrap();
    }
    dir
}

fn runs(dir: &Path, json: &[(&str, &str)]) {
    fs::create_dir_all(dir).unwrap();
    for (name, body) in json {
        fs::write(dir.join(name), body).unwrap();
    }
}

#[test]
fn the_root_is_the_nearest_folder_with_odd_tasks() {
    let dir = repo(&[("a.md", "- [ ] **T1** x\n")]);
    let deep = dir.path().join("crates/app");
    fs::create_dir_all(&deep).unwrap();
    assert_eq!(find_root(&deep).as_deref(), Some(dir.path()));
    assert_eq!(find_root(Path::new("/no/such/folder")), None);
}

#[test]
fn a_run_on_an_item_shows_its_state_and_picks_its_file() {
    let dir = repo(&[
        ("a.md", "- [ ] **T1** other\n"),
        ("b.md", "# B\n- [x] **T1** one\n- [ ] **T2** two\n"),
    ]);
    let state = tempfile::tempdir().unwrap();
    runs(
        state.path(),
        &[(
            "r1.json",
            r#"{"id":"r1","file":"odd/tasks/b.md","item":"T2","path":"/p","branch":"nope","terminal":"t","state":"running","started":1}"#,
        )],
    );
    let got = load(dir.path(), state.path(), None);
    assert_eq!(got.files, ["a.md", "b.md"]);
    assert_eq!(got.picked, Some(1));
    let Shown::Plan(model) = got.shown else {
        panic!("want a plan");
    };
    assert_eq!(model.title, "B");
    assert_eq!(model.rows[0].status, Status::Done);
    assert_eq!(model.rows[1].status, Status::Run(RunState::Running));
    assert_eq!(model.branch, "nope");
}

#[test]
fn a_picked_file_wins_over_the_choice() {
    let dir = repo(&[("a.md", "- [ ] **T1** a\n"), ("b.md", "- [ ] **T1** b\n")]);
    let got = load(dir.path(), Path::new("/no/runs"), Some(0));
    assert_eq!(got.picked, Some(0));
}

#[test]
fn an_empty_plan_and_an_unreadable_one_do_not_crash() {
    let dir = repo(&[("a.md", "# Nothing here\n")]);
    let none = Path::new("/no/runs");
    // No run and nothing unchecked: the newest file still shows.
    assert_eq!(load(dir.path(), none, None).shown, Shown::Empty);
    let dir = repo(&[("a.md", "- [ ] **T1** a\n")]);
    fs::write(dir.path().join("odd/tasks/a.md"), [0xff, 0xfe, 0x00]).unwrap();
    let got = load(dir.path(), none, Some(0));
    assert_eq!(got.shown, Shown::Unreadable);
    let dir = repo(&[("a.md", "# Nothing here\n")]);
    assert_eq!(load(dir.path(), none, Some(0)).shown, Shown::Empty);
}

#[test]
fn a_folder_without_plans_has_none() {
    let dir = tempfile::tempdir().unwrap();
    let got = load(dir.path(), Path::new("/no/runs"), None);
    assert_eq!(got.shown, Shown::None);
    assert!(got.files.is_empty());
}
