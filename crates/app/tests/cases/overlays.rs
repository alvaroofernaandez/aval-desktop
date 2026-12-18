//! A click on an overlay's scrim must not take the keys from it: Esc still closes (#220).

use super::*;
use gpui::{Modifiers, point, px};

fn open_focused() -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    window
        .update(&mut cx, |view, window, cx| {
            let focus = view.opener_focus(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    (cx, window, frame)
}

/// Clicks the scrim at `(x, y)`, outside the card, then presses Esc.
pub fn click_scrim_then_esc(
    cx: &mut VisualTestAppContext,
    window: WindowHandle<FrameView>,
    (x, y): (f32, f32),
) {
    cx.simulate_click(window.into(), point(px(x), px(y)), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
}

pub fn esc_closes_the_help_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open_focused();
    cx.simulate_keystrokes(window.into(), "cmd-/");
    cx.run_until_parked();
    assert!(frame.read_with(&cx, |v, _| v.help_open()));
    click_scrim_then_esc(&mut cx, window, (10., 300.));
    assert!(!frame.read_with(&cx, |v, _| v.help_open()));
}

pub fn esc_closes_the_palette_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open_focused();
    act(&mut cx, window, "app.palette");
    assert!(frame.read_with(&cx, |v, _| v.palette_open()));
    click_scrim_then_esc(&mut cx, window, (10., 300.));
    assert!(!frame.read_with(&cx, |v, _| v.palette_open()));
}

pub fn esc_closes_usage_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open_focused();
    frame.update(&mut cx, |v, _| v.set_review_socket("/nonexistent".into()));
    act(&mut cx, window, "agent.usage");
    assert!(frame.read_with(&cx, |v, _| v.usage_open()));
    click_scrim_then_esc(&mut cx, window, (10., 300.));
    assert!(!frame.read_with(&cx, |v, _| v.usage_open()));
}

pub fn esc_closes_settings_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open_focused();
    cx.simulate_keystrokes(window.into(), "cmd-,");
    cx.run_until_parked();
    assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
    click_scrim_then_esc(&mut cx, window, (10., 300.));
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
}

/// An overlay with one focusable child, built the way the overlays are.
struct Probe {
    sheet: gpui::FocusHandle,
    input: gpui::FocusHandle,
}

impl gpui::Render for Probe {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        use gpui::{ParentElement, Styled, div, prelude::*};
        aval_desktop::features::scrim::scrim(&self.sheet).child(
            div()
                .id("sheet")
                .occlude()
                .track_focus(&self.sheet)
                .absolute()
                .left(px(100.))
                .top(px(100.))
                .w(px(300.))
                .h(px(200.))
                .child(div().id("input").track_focus(&self.input).size_full()),
        )
    }
}

/// A click inside the card keeps the focus of the child it lands on; a click on the scrim
/// hands it to the overlay.
pub fn a_click_inside_the_card_keeps_the_focus_of_its_child() {
    let mut cx = VisualTestAppContext::with_asset_source(
        gpui_platform::current_platform(false),
        Arc::new(NoAssets),
    );
    let window = cx
        .open_offscreen_window(gpui::size(px(600.), px(400.)), |_, cx| {
            cx.new(|cx| Probe {
                sheet: cx.focus_handle(),
                input: cx.focus_handle(),
            })
        })
        .unwrap();
    cx.run_until_parked();
    let (sheet, input) = window
        .read_with(&cx, |p, _| (p.sheet.clone(), p.input.clone()))
        .unwrap();
    let focused = |cx: &mut VisualTestAppContext, h: &gpui::FocusHandle| {
        window.update(cx, |_, w, _| h.is_focused(w)).unwrap()
    };
    cx.simulate_click(window.into(), point(px(200.), px(200.)), Modifiers::none());
    cx.run_until_parked();
    assert!(
        focused(&mut cx, &input),
        "the click inside focused the input"
    );
    cx.simulate_click(window.into(), point(px(10.), px(10.)), Modifiers::none());
    cx.run_until_parked();
    assert!(
        focused(&mut cx, &sheet),
        "the click on the scrim focused the sheet"
    );
}
