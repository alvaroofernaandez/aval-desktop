//! The `path:line` links of the terminals (#16): each view learns the cwd of
//! its terminal, and a launch that fails becomes a toast.

use aval_desktop_core::i18n::t;
use aval_desktop_core::inbox::{Toast, ToastIcon};
use gpui::{Context, Entity};

use super::FrameView;
use crate::features::terminal::links::Ctx;
use crate::features::terminal::view::{TerminalEvent, TerminalView};

impl FrameView {
    /// Gives `view` the cwd of terminal `id` and listens for failed launches.
    pub(super) fn wire_links(
        &mut self,
        id: &str,
        view: &Entity<TerminalView>,
        cx: &mut Context<Self>,
    ) {
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let cwd = tabs
            .flat_map(|tab| tab.panes.values())
            .find(|t| t.id == id)
            .map(|t| t.cwd.clone());
        if let Some(cwd) = cwd.filter(|c| !c.is_empty()) {
            view.update(cx, |v, _| v.set_links(Ctx::for_cwd(&cwd)));
        }
        cx.subscribe(view, |this, _, event: &TerminalEvent, cx| match event {
            TerminalEvent::OpenFailed => {
                let toast = Toast::new(ToastIcon::Error, t("links.open_failed"));
                this.push_toast(toast, cx);
            }
        })
        .detach();
    }
}
