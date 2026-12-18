//! The `path:line` links and pins of the terminals (#16): each view learns the
//! cwd of its terminal, a failed launch becomes a toast, and the "Fijados" bar
//! lists the pins of the focused terminal's repo.

use aval_desktop_core::i18n::t;
use aval_desktop_core::inbox::{Toast, ToastIcon};
use aval_desktop_core::panels::Pin;
use aval_desktop_core::terminal::links::{Found, Link};
use gpui::{Context, Div, Entity, Stateful};

use super::FrameView;
use crate::features::panels::bar::{self, Handlers};
use crate::features::terminal::links::{self, Click, Ctx, Hit};
use crate::features::terminal::view::{TerminalEvent, TerminalView};
use crate::theme::colors::Colors;

impl FrameView {
    /// Gives `view` the cwd of terminal `id` and listens for what it raises.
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
            let ctx = Ctx::for_cwd(&cwd);
            self.pins.roots.insert(id.to_string(), ctx.root.clone());
            view.update(cx, |v, _| v.set_links(ctx));
        }
        let id = id.to_string();
        cx.subscribe(
            view,
            move |this, _, event: &TerminalEvent, cx| match event {
                TerminalEvent::OpenFailed => this.open_failed(cx),
                TerminalEvent::Diagram(path) => this.open_diagram(path.clone(), cx),
                TerminalEvent::Pin(pin) => {
                    if let Some(root) = this.pins.roots.get(&id).cloned() {
                        this.pins.held.add(&root, pin.clone());
                        cx.notify();
                    }
                }
            },
        )
        .detach();
    }

    fn open_failed(&mut self, cx: &mut Context<Self>) {
        let toast = Toast::new(ToastIcon::Error, t("links.open_failed"));
        self.push_toast(toast, cx);
    }

    pub(super) fn focused_root(&self) -> Option<String> {
        let panes = self.model.columns.iter().flat_map(|c| &c.panes);
        let focused = panes.into_iter().find(|p| p.focused)?;
        self.pins.roots.get(&focused.terminal).cloned()
    }

    fn focused_pins(&self) -> Vec<Pin> {
        let root = self.focused_root();
        root.map(|r| self.pins.held.list(&r).to_vec())
            .unwrap_or_default()
    }

    /// The "Fijados" bar of the focused terminal's repo; none without pins.
    pub(super) fn pins_bar(
        &self,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let on = Handlers {
            open: FrameView::open_pin,
            remove: FrameView::remove_pin,
            pin_line: FrameView::pin_line,
        };
        bar::bar(&self.focused_pins(), c, &on, cx)
    }

    /// A click on a link pin opens its file like a click on the link.
    fn open_pin(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(pin) = self.focused_pins().into_iter().nth(i) else {
            return;
        };
        if let (Some(path), Some(line)) = (pin.path, pin.line) {
            self.open_in_editor(path, line, cx);
        }
    }

    /// Opens `path` at `line` with `editor.command`; a failed launch is a toast.
    pub(super) fn open_in_editor(&mut self, path: String, line: u32, cx: &mut Context<Self>) {
        let hit = Hit {
            line: 0,
            link: Link {
                start: 0,
                len: 0,
                path: path.clone(),
                line,
                col: None,
            },
            found: Found::At(path),
        };
        let editor = links::editor_command();
        if links::open(&hit, &editor, &mut links::Process::new()) == Click::Failed {
            self.open_failed(cx);
        }
    }

    /// The bar's "Fijar línea": the focused terminal pins its selection.
    fn pin_line(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.focused_terminal() {
            view.update(cx, |v, cx| v.pin(cx));
        }
    }

    fn remove_pin(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(root) = self.focused_root() else {
            return;
        };
        if let Some(pin) = self.focused_pins().into_iter().nth(i) {
            self.pins.held.remove(&root, pin.kind, &pin.label);
            cx.notify();
        }
    }
}
