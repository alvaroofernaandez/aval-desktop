//! The usage overlay (`agent.usage`, leader `a u`): opens over the window, Esc closes it.

use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::usage::source::real;
use crate::features::usage::view::{UsageEvent, UsageView};

impl FrameView {
    pub fn usage_open(&self) -> bool {
        self.shell.usage.is_some()
    }

    /// Opens the overlay; it needs core's socket, so a window without one only logs.
    pub(super) fn open_usage(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.shell.usage.is_some() {
            return;
        }
        let Some(socket) = self.review_socket.clone() else {
            tracing::info!("agent.usage: no core wired");
            return;
        };
        let theme = self.theme;
        let view = cx.new(|cx| UsageView::new(real(socket), theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, _, _: &UsageEvent, _, cx| {
            this.shell.usage = None;
            this.focus_pending = true;
            cx.notify();
        })
        .detach();
        self.shell.usage = Some(view);
    }

    pub(super) fn usage_view(&self) -> Option<Entity<UsageView>> {
        self.shell.usage.clone()
    }
}
