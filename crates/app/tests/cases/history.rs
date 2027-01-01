//! Host cases for the past conversations (#41): the picker lists what core finds, and a
//! rename or a delete of such a row is kept in the desktop's own file.

use super::*;
use aval_desktop::features::history::picker::PickerEvent;
use aval_desktop::features::history::read::Found;
use aval_desktop::features::history::store::Held;
use aval_desktop_core::history::Record;

pub fn a_found_session_can_be_renamed_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let row = |id: &str, last| Record {
        id: id.into(),
        agent: "claude".into(),
        title: format!("prompt {id}"),
        last,
        ..Record::default()
    };
    let rows = vec![row("x", 2), row("y", 1)];
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_history(
            Held::open(Some(path.clone())),
            Arc::new(move |_, _| {
                Ok(Some(Found {
                    rows: rows.clone(),
                    ..Found::default()
                }))
            }),
        )
    });
    act(&mut cx, window, "history.open");
    let view = frame.read_with(&cx, |v, _| v.history_view()).unwrap();
    let titles = |cx: &VisualTestAppContext| view.read_with(cx, |v, _| v.titles());
    assert_eq!(titles(&cx), ["prompt x", "prompt y"]);
    for ev in [
        PickerEvent::Rename {
            record: row("x", 2),
            title: "Mi nombre".into(),
        },
        PickerEvent::Delete("y".into()),
    ] {
        view.update(&mut cx, |_, cx| cx.emit(ev));
        cx.run_until_parked();
    }
    assert_eq!(titles(&cx), ["Mi nombre"]);
    let kept = Held::open(Some(path)).store;
    assert_eq!(kept.records[0].title, "Mi nombre");
    assert_eq!(kept.deleted, ["y"]);
}
