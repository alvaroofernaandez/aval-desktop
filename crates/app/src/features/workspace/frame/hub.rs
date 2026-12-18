//! The hub sheet (`hub.open`, `hub.open_<page>`): opens over the window, Esc closes
//! it and the focus goes back to the pane.

use aval_desktop_core::hub::Page;
use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::hub::overview::{Card, Overview};
use crate::features::hub::reads::{self, Reads};
use crate::features::hub::shell::{HubEvent, HubView};

impl FrameView {
    /// The page of the open sheet; none while it is closed.
    pub fn hub_page(&self, cx: &gpui::App) -> Option<Page> {
        self.hub.as_ref().map(|v| v.read(cx).page)
    }

    /// What Resumen shows now; none while the sheet is closed.
    pub fn hub_overview(&self, cx: &gpui::App) -> Option<Overview> {
        self.hub.as_ref().map(|v| v.read(cx).overview.clone())
    }

    /// Replaces the reads the sheet reads with (tests fake it).
    pub fn set_hub_reads(&mut self, reads: Reads) {
        self.hub_reads = Some(reads);
    }

    pub fn hub_retry(&mut self, card: Card, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                let reads = v.reads.clone();
                v.read(card, &reads, cx);
            });
        }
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
        // Only an absolute folder: core refuses a relative `cwd`.
        let space = self.model.space.clone().unwrap_or_default();
        let folder = Some(self.workspace_folder(&space)).filter(|f| f.starts_with('/'));
        let reads = self
            .hub_reads
            .clone()
            .unwrap_or_else(|| reads::real(self.review_socket.clone(), folder));
        let view = cx.new(|cx| HubView::new(page, theme, reads, cx));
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
