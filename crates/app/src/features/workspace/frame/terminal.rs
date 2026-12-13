//! The terminal actions of the window: copy, paste, find and the font zoom.
//! Copy, paste and find belong to the focused pane's view; the zoom is the
//! window's, as every terminal takes the same size.

use aval_desktop_core::settings::FontSize;
use aval_desktop_core::terminal::zoom;
use gpui::{Context, Entity};

use super::FrameView;
use crate::features::settings::store::{config_path, save_font_size};
use crate::features::terminal::view::TerminalView;

impl FrameView {
    /// Runs `id` if it is one of the terminal actions; false for any other.
    pub(super) fn terminal_action(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match id {
            "terminal.copy" => self.on_focused(cx, |v, cx| v.copy(cx)),
            "terminal.paste" => self.on_focused(cx, |v, cx| v.paste(cx)),
            "panels.pin" => self.on_focused(cx, |v, cx| v.pin(cx)),
            "terminal.search" => self.on_focused(cx, |v, cx| v.open_find(cx)),
            "app.zoom_in" => self.zoom(Some(1), cx),
            "app.zoom_out" => self.zoom(Some(-1), cx),
            "app.zoom_reset" => self.zoom(None, cx),
            _ => return false,
        }
        true
    }

    pub(super) fn focused_terminal(&self) -> Option<Entity<TerminalView>> {
        let panes = self.model.columns.iter().flat_map(|c| &c.panes);
        let focused = panes.into_iter().find(|p| p.focused)?;
        self.terminals.get(&focused.terminal).cloned()
    }

    fn on_focused(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut TerminalView, &mut Context<TerminalView>),
    ) {
        if let Some(view) = self.focused_terminal() {
            view.update(cx, f);
        }
    }

    /// One step (or the default for `None`) of the terminal font, saved in
    /// `desktop.toml`. Core hears of the new grid from the views' next paint.
    fn zoom(&mut self, delta: Option<i8>, cx: &mut Context<Self>) {
        let Some((_, px)) = self.core.as_ref() else {
            return;
        };
        let now = FontSize::new(*px).unwrap_or_default();
        let next = delta.map_or_else(zoom::reset, |d| zoom::step(now, d));
        if next == now {
            return;
        }
        self.apply_font_size(next.get(), cx);
        let Some(path) = config_path(|k| std::env::var(k).ok()) else {
            return;
        };
        cx.background_executor()
            .spawn(async move {
                if let Err(err) = save_font_size(&path, next) {
                    tracing::warn!("desktop.toml not written: {err}");
                }
            })
            .detach();
    }

    /// Every terminal, and the ones opened later, use `px`.
    pub(super) fn apply_font_size(&mut self, px: u8, cx: &mut Context<Self>) {
        if let Some((_, size)) = self.core.as_mut() {
            *size = px;
        }
        for view in self.terminals.values() {
            view.update(cx, |v, cx| {
                if v.font_size() != px {
                    v.set_font_size(px, cx);
                }
            });
        }
    }
}
