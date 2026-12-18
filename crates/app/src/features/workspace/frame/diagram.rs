//! The Mermaid view beside the panes (#18): a click on a terminal link to a
//! Markdown file with a Mermaid block opens it; Esc closes it and Enter opens
//! the file in the editor at the block.

use std::path::PathBuf;

use gpui::{
    App, AppContext, Context, Div, Entity, Focusable, Subscription, Window, div, prelude::*, px,
};

use super::FrameView;
use crate::features::panels::diagram::{DiagramEvent, DiagramView};

/// The width of the panel beside the panes.
const WIDTH: f32 = 560.;

/// The open Mermaid view and what it raises.
pub(super) struct Mount {
    view: Entity<DiagramView>,
    /// The view takes the focus at the next frame drawn.
    focus: bool,
    _events: Subscription,
}

impl Mount {
    /// Gives the view the focus once, after it was opened.
    pub(super) fn take_focus(&mut self, window: &mut Window, cx: &mut App) {
        if std::mem::take(&mut self.focus) {
            let handle = self.view.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
    }

    /// The panel to draw beside the panes.
    pub(super) fn panel(&self) -> Div {
        let view = self.view.clone();
        div().w(px(WIDTH)).h_full().flex_none().child(view)
    }
}

impl FrameView {
    /// Shows the diagrams of `path` beside the panes; it takes the focus at the
    /// next frame. A view already open is replaced.
    pub fn open_diagram(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let theme = self.theme;
        let view = cx.new(|cx| DiagramView::new(path, theme, cx));
        let events = cx.subscribe(&view, |this, _, event: &DiagramEvent, cx| match event {
            DiagramEvent::Close => {
                this.diagram = None;
                this.focus_pending = true;
                cx.notify();
            }
            DiagramEvent::Edit { path, line } => {
                this.open_in_editor(path.display().to_string(), *line, cx)
            }
        });
        self.diagram = Some(Mount {
            view,
            focus: true,
            _events: events,
        });
        cx.notify();
    }

    /// The file the open Mermaid view shows, for tests.
    pub fn diagram_shown(&self, cx: &gpui::App) -> Option<PathBuf> {
        Some(self.diagram.as_ref()?.view.read(cx).path().to_path_buf())
    }
}
