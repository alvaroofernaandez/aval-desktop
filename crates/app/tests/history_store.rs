use aval_desktop::features::history::read::record_from;
use aval_desktop::features::history::store::{Held, history_path};
use aval_desktop_core::history::Record;
use aval_desktop_protocol::types::HistoryRow;

fn tmp() -> std::path::PathBuf {
    tempfile::tempdir()
        .unwrap()
        .keep()
        .join("aval/desktop/history.json")
}

fn rec(id: &str) -> Record {
    Record {
        id: id.into(),
        title: "t".into(),
        ..Record::default()
    }
}

#[test]
fn the_history_file_lives_under_the_state_dir() {
    let var = |k: &str| (k == "XDG_STATE_HOME").then(|| "/s".to_string());
    assert_eq!(
        history_path(var).unwrap().to_str(),
        Some("/s/aval/desktop/history.json")
    );
    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        history_path(home).unwrap().to_str(),
        Some("/h/.local/state/aval/desktop/history.json")
    );
}

#[test]
fn a_rename_and_a_delete_survive_a_restart() {
    let path = tmp();
    let mut held = Held::open(Some(path.clone()));
    assert!(held.edit(|s| s.rename(&rec("a"), "Nuevo")));
    held.edit(|s| s.delete("z"));
    let again = Held::open(Some(path));
    assert_eq!(again.store.records[0].title, "Nuevo");
    assert_eq!(again.store.deleted, ["z"]);
}

#[test]
fn an_invalid_file_is_left_untouched() {
    let path = tmp();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not json").unwrap();
    let mut held = Held::open(Some(path.clone()));
    held.edit(|s| s.upsert(rec("a")));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{ not json");
}

#[test]
fn a_row_of_core_becomes_a_record() {
    let row = HistoryRow {
        id: "i".into(),
        agent: "claude".into(),
        cwd: "/w/app".into(),
        last: "2026-12-10T10:00:00.512Z".into(),
        excerpt: "arregla el fallo".into(),
        here: true,
    };
    let r = record_from(row, true);
    assert_eq!((r.agent.as_str(), r.project.as_str()), ("claude", "/w/app"));
    assert_eq!(
        (r.last, r.title.as_str()),
        (1_796_896_800, "arregla el fallo")
    );
    assert_eq!((r.turns, r.here, r.matched), (None, true, true));
}
