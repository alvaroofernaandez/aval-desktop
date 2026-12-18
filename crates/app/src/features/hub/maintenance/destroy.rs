//! The no-undo dialogs of ModalsDestructive (#47): delete a secret, reset or remove a test
//! environment, uninstall, restore a copy. Each asks first with Cancelar focused; the CLI
//! runs only after the confirm. The pages that open the last three are #48 and Ajustes.

use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Kind, mono, muted, title};
use crate::theme::colors::Colors;

impl HubView {
    /// Opens the dialog of `what`, with Cancelar focused.
    pub fn open_destroy(&mut self, what: Destroy, cx: &mut Context<Self>) {
        let job = Job::tty(what.args());
        self.open_with(Kind::Destroy, Default::default(), job, cx);
        if let Some(d) = &mut self.dialog {
            d.destroy = Some(what);
        }
        self.focus_cancel = true;
    }

    /// The secret that was deleted, when the open dialog is that one.
    pub(super) fn deleted_secret(&self) -> bool {
        let what = self.dialog.as_ref().and_then(|d| d.destroy.as_ref());
        matches!(what, Some(Destroy::Secret(_)))
    }

    pub(super) fn destroy_preview(
        &self,
        body: Div,
        what: &Destroy,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let stem = what.stem();
        let key = |part: &str| format!("hub.destroy.{stem}.{part}");
        let target = [("name", what.target())];
        body.child(title(t_with(&key("title"), &target)))
            .child(muted(t_with(&key("lede"), &target), c))
            .child(div().text_color(c.fail).child(t("hub.destroy.undo")))
            .child(mono(format!("aval {}", what.args().join(" ")), c))
            .child(self.safe_buttons(t(&key("ok")), true, true, c, cx))
    }
}
