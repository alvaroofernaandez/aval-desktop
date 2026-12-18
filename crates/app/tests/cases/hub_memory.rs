//! Host cases for Memoria (#20): the search runs through the read with the type of the chip,
//! after a pause in typing and never with a blank query; its empty, old-core and error
//! states; and Copiar.

use std::time::Duration;

use super::hub::reads;
use super::*;
use aval_desktop::features::hub::memory::{Backend, MemoryReads};
use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_memory::{Chip, Hit};

fn hit(id: &str, kind: &str, content: &str) -> Hit {
    Hit {
        id: id.into(),
        project: "aval-desktop".into(),
        kind: kind.into(),
        title: format!("title {id}"),
        content: content.into(),
        created_at: Some("2026-12-07T10:00:00Z".into()),
    }
}

type Asked = Arc<Mutex<Vec<(String, Option<String>)>>>;

/// A read that records what it was asked; it fails `fail` times first, then answers `hits`
/// (`None` is a core without the method).
fn fake(hits: Option<Vec<Hit>>, fail: usize) -> (MemoryReads, Asked) {
    let asked: Asked = Arc::default();
    let (a, left) = (asked.clone(), Arc::new(Mutex::new(fail)));
    let reads = MemoryReads {
        search: Arc::new(move |query, kind| {
            a.lock().unwrap().push((query.into(), kind.map(Into::into)));
            let mut left = left.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                return Err("boom".into());
            }
            Ok(hits.clone())
        }),
        status: Arc::new(|| Ok(Backend::Unknown)),
    };
    (reads, asked)
}

fn open_page(
    memory: MemoryReads,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_memory_reads(memory);
    });
    act(&mut cx, window, "hub.open_memory");
    (cx, window, frame)
}

fn shown(
    frame: &Entity<FrameView>,
    cx: &VisualTestAppContext,
) -> (String, Chip, Load<Vec<Hit>>, usize) {
    frame.read_with(cx, |v, cx| v.hub_memory(cx)).unwrap()
}

/// Typing waits for a pause, then asks once with the whole query; a chip asks at once with
/// its core type; "Todo" sends none.
pub fn typing_searches_after_a_pause_and_a_chip_searches_with_its_type() {
    let hits = vec![hit("1", "decision", "a"), hit("2", "bug", "b")];
    let (memory, asked) = fake(Some(hits.clone()), 0);
    let (mut cx, _, frame) = open_page(memory);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("re", cx));
    frame.update(&mut cx, |v, cx| v.hub_memory_type("con", cx));
    cx.run_until_parked();
    assert!(
        asked.lock().unwrap().is_empty(),
        "no search before the pause"
    );
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(*asked.lock().unwrap(), [("recon".into(), None)]);
    assert_eq!(shown(&frame, &cx).2, Load::Ready(hits));
    frame.update(&mut cx, |v, cx| v.hub_memory_chip(Chip::Bug, cx));
    cx.run_until_parked();
    assert_eq!(
        asked.lock().unwrap()[1],
        ("recon".into(), Some("bug".into()))
    );
    frame.update(&mut cx, |v, cx| v.hub_memory_chip(Chip::All, cx));
    cx.run_until_parked();
    assert_eq!(asked.lock().unwrap()[2], ("recon".into(), None));
}

/// A blank query asks nothing, whatever the chip.
pub fn a_blank_query_asks_core_nothing() {
    let (memory, asked) = fake(Some(vec![hit("1", "bug", "a")]), 0);
    let (mut cx, _, frame) = open_page(memory);
    frame.update(&mut cx, |v, cx| v.hub_memory_chip(Chip::Bug, cx));
    frame.update(&mut cx, |v, cx| v.hub_memory_type("  ", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(shown(&frame, &cx).2, Load::Ready(vec![]));
}

/// An empty answer is an empty list; a core without the method is told apart; a failed
/// search says so and Reintentar asks again.
pub fn empty_old_core_and_failed_searches_are_told_apart() {
    let (memory, _) = fake(Some(vec![]), 0);
    let (mut cx, _, frame) = open_page(memory);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("zzz", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx).2, Load::Ready(vec![]));

    let (old, _) = fake(None, 0);
    let (mut cx, _, frame) = open_page(old);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx).2, Load::Unsupported);

    let (memory, asked) = fake(Some(vec![hit("1", "bug", "a")]), 1);
    let (mut cx, _, frame) = open_page(memory);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx).2, Load::Failed("boom".into()));
    frame.update(&mut cx, |v, cx| v.hub_memory_retry(cx));
    cx.run_until_parked();
    assert_eq!(
        shown(&frame, &cx).2,
        Load::Ready(vec![hit("1", "bug", "a")])
    );
    assert_eq!(asked.lock().unwrap().len(), 2);
}

/// The first result is open; opening another moves it, and Copiar puts the open one's
/// content on the clipboard.
pub fn copiar_puts_the_content_of_the_open_result_on_the_clipboard() {
    let hits = vec![
        hit("1", "decision", "first body"),
        hit("2", "bug", "second body"),
    ];
    let (memory, _) = fake(Some(hits), 0);
    let (mut cx, _, frame) = open_page(memory);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx).3, 0);
    frame.update(&mut cx, |v, cx| v.hub_memory_copy(cx));
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("first body")
    );
    frame.update(&mut cx, |v, cx| v.hub_memory_open(1, cx));
    frame.update(&mut cx, |v, cx| v.hub_memory_copy(cx));
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("second body")
    );
}

/// The sheet opens on Memoria and keeps what was typed.
pub fn the_page_keeps_the_query_and_opens_on_the_memory_page() {
    let (memory, _) = fake(Some(vec![]), 0);
    let (mut cx, _, frame) = open_page(memory);
    let page = frame.read_with(&cx, |v, cx| v.hub_page(cx));
    assert_eq!(page, Some(aval_desktop_core::hub::Page::Memory));
    frame.update(&mut cx, |v, cx| v.hub_memory_type("keep", cx));
    assert_eq!(shown(&frame, &cx).0, "keep");
}

/// `fake` with `status` as what `memory.status` answers.
fn with_status(status: Result<Backend, String>) -> (MemoryReads, Asked) {
    let (mut memory, asked) = fake(Some(vec![hit("1", "bug", "a")]), 0);
    memory.status = Arc::new(move || status.clone());
    (memory, asked)
}

fn backend(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Backend {
    frame
        .read_with(cx, |v, cx| v.hub_memory_backend(cx))
        .unwrap()
}

/// A core with no memory store: the page knows it as it opens and searches nothing.
pub fn a_core_without_a_memory_store_is_not_searched() {
    let (memory, asked) = with_status(Ok(Backend::Missing));
    let (mut cx, _, frame) = open_page(memory);
    cx.run_until_parked();
    assert_eq!(backend(&frame, &cx), Backend::Missing);
    frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert!(asked.lock().unwrap().is_empty());
}

/// The store core names is kept for the header, and the page still searches.
pub fn the_store_core_names_is_kept_and_the_page_still_searches() {
    let (memory, asked) = with_status(Ok(Backend::Store("engram".into())));
    let (mut cx, _, frame) = open_page(memory);
    cx.run_until_parked();
    assert_eq!(backend(&frame, &cx), Backend::Store("engram".into()));
    frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
    cx.executor().advance_clock(Duration::from_millis(400));
    cx.run_until_parked();
    assert_eq!(asked.lock().unwrap().len(), 1);
}

/// An older core or a failed status read behaves as before: the page searches.
pub fn an_unknown_or_failed_status_keeps_todays_behaviour() {
    for status in [Ok(Backend::Unknown), Err("boom".to_string())] {
        let (memory, asked) = with_status(status);
        let (mut cx, _, frame) = open_page(memory);
        cx.run_until_parked();
        assert_eq!(backend(&frame, &cx), Backend::Unknown);
        frame.update(&mut cx, |v, cx| v.hub_memory_type("x", cx));
        cx.executor().advance_clock(Duration::from_millis(400));
        cx.run_until_parked();
        assert_eq!(asked.lock().unwrap().len(), 1);
    }
}
