//! Host cases for the hub sheet (#46): the action and the palette actions
//! open it, a page that ships no view stays shut, Esc closes it, and the keys
//! reach the window again afterwards.

use super::*;
use aval_desktop_core::hub::Page;

fn page(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Page> {
    frame.read_with(cx, |v, cx| v.hub_page(cx))
}

/// `hub.open` shows Resumen and takes the keys; Esc closes it, and the action
/// opens it again. (The chord itself is checked on the registry: a window with
/// no terminal has no focus for a chord to travel through.)
pub fn the_hub_opens_on_its_action_and_esc_closes_it() {
    let (mut cx, window, frame) = open();
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}

/// A palette entry of a page that is not built does nothing; Resumen's opens.
pub fn only_the_resumen_entry_opens_a_page() {
    let (mut cx, window, frame) = open();
    act(&mut cx, window, "hub.open_guard");
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open_overview");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}

/// The aval chip of the sidebar footer opens the hub.
pub fn the_aval_chip_opens_the_hub() {
    use aval_desktop::features::workspace::sidebar::Pick;
    let (mut cx, _window, frame) = open();
    let side = frame.read_with(&cx, |v, _| v.sidebar_entity().unwrap());
    cx.update(|cx| side.update(cx, |_, cx| cx.emit(Pick::Hub)));
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}
