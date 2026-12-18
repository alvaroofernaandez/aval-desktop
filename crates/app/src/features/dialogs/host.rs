//! A window dialog over the scrim, and the focus back to its opener on close.

use crate::features::scrim::scrim;
use gpui::{AnyView, App, FocusHandle, Hsla, IntoElement, Window, div, prelude::*, px};

struct Hosted {
    view: AnyView,
    /// What had the focus when the dialog opened.
    opener: FocusHandle,
    /// The dialog's own handle: a click on the scrim gives the keys back to it.
    focus: FocusHandle,
    /// The dialog's width and, if fixed, its height in px.
    size: (f32, Option<f32>),
    /// Hung at (top, right) px from the window's corner with no scrim; none is centred on the scrim.
    anchor: Option<(f32, f32)>,
}

/// One hosted dialog at a time; the dialog view queues its own requests.
#[derive(Default)]
pub struct Host {
    hosted: Option<Hosted>,
}

impl Host {
    pub fn is_open(&self) -> bool {
        self.hosted.is_some()
    }

    /// Shows `view` (of `size`: width, fixed height) and moves the focus to `focus`, the
    /// dialog's own handle; `opener` gets the focus back on close. Nothing
    /// happens while a dialog is open.
    pub fn open(
        &mut self,
        view: AnyView,
        size: (f32, Option<f32>),
        focus: &FocusHandle,
        opener: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.open_at(view, size, None, focus, opener, window, cx);
    }

    /// Like `open`, but the view hangs `(top, right)` px from the window's top
    /// right corner and nothing dims the rest (a popover under a title-bar control).
    #[allow(clippy::too_many_arguments)]
    pub fn open_anchored(
        &mut self,
        view: AnyView,
        width: f32,
        anchor: (f32, f32),
        focus: &FocusHandle,
        opener: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.open_at(view, (width, None), Some(anchor), focus, opener, window, cx);
    }

    #[allow(clippy::too_many_arguments)]
    fn open_at(
        &mut self,
        view: AnyView,
        size: (f32, Option<f32>),
        anchor: Option<(f32, f32)>,
        focus: &FocusHandle,
        opener: FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.hosted.is_some() {
            return;
        }
        window.focus(focus, cx);
        self.hosted = Some(Hosted {
            view,
            opener,
            focus: focus.clone(),
            size,
            anchor,
        });
    }

    /// Closes the dialog and gives the focus back to its opener.
    pub fn close(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(hosted) = self.hosted.take() {
            window.focus(&hosted.opener, cx);
        }
    }

    /// The scrim with the dialog centred on it; none while closed.
    pub fn overlay(&self, tint: Hsla) -> Option<impl IntoElement + use<>> {
        let Hosted {
            view,
            size,
            anchor,
            focus,
            ..
        } = self.hosted.as_ref()?;
        let sized = div()
            .w(px(size.0))
            .when_some(size.1, |d, h| d.h(px(h)))
            .child(view.clone());
        Some(match *anchor {
            Some((top, right)) => div()
                .absolute()
                .top(px(top))
                .right(px(right))
                .child(sized)
                .into_any_element(),
            None => scrim(focus)
                .flex()
                .items_center()
                .justify_center()
                .bg(tint)
                .child(sized.occlude())
                .into_any_element(),
        })
    }
}
