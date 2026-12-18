//! The hub sheet (`hub.open`, `hub.open_<page>`): opens over the window, Esc closes
//! it and the focus goes back to the pane.

use aval_desktop_core::hub::Page;
use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::hub::shell::{HubEvent, HubView};

impl FrameView {
    /// The page of the open sheet; none while it is closed.
    pub fn hub_page(&self, cx: &gpui::App) -> Option<Page> {
        self.hub.as_ref().map(|v| v.read(cx).page)
    }

    pub fn hub_open(&self) -> bool {
        self.hub.is_some()
    }

    /// Opens the sheet on `page`; a page that does not ship opens nothing.
    pub(super) fn open_hub(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if !page.built() {
            return;
        }
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                v.page = page;
                cx.notify();
            });
            return;
        }
        let theme = self.theme;
        let view = cx.new(|cx| HubView::new(page, theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, _, _: &HubEvent, _, cx| {
            this.hub = None;
            this.focus_pending = true;
            cx.notify();
        })
        .detach();
        self.hub = Some(view);
        cx.notify();
    }

    pub(super) fn hub_view(&self) -> Option<Entity<HubView>> {
        self.hub.clone()
    }
}
