//! Host cases for the hub sheet (#46): the action and the palette actions
//! open it, a page that ships no view stays shut, Esc closes it, and the keys
//! reach the window again afterwards.

use super::*;
use aval_desktop_core::hub::Page;
use gpui::{Modifiers, point, px};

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

fn on_frame(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>) -> bool {
    window
        .update(cx, |view, window, cx| {
            view.opener_focus(cx).is_focused(window)
        })
        .unwrap()
}

/// The sheet takes the focus and Esc gives it back to where it was.
pub fn esc_gives_the_focus_back_after_the_hub_closes() {
    let (mut cx, window, _) = open();
    window
        .update(&mut cx, |view, window, cx| {
            let focus = view.opener_focus(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    assert!(on_frame(&mut cx, window));
    act(&mut cx, window, "hub.open");
    assert!(!on_frame(&mut cx, window), "the sheet holds the focus");
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert!(on_frame(&mut cx, window), "the focus is back");
}

/// A click on the scrim, outside the sheet, must not take the keys from it: Esc still closes.
pub fn esc_closes_the_hub_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open();
    act(&mut cx, window, "hub.open");
    cx.simulate_click(window.into(), point(px(10.), px(300.)), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), None);
}
