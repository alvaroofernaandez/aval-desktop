//! Restaurar…: names what `aval restore <id>` will overwrite and asks first. The
//! confirm is destructive, so Cancelar has the focus: Enter cancels, Tab moves.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_backups::{self, rows};
use aval_desktop_core::hub_run::Phase;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Kind, close_row, counted, details, mono, muted, ringed, title};
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

/// Paths listed before "y N más".
const SHOWN: usize = 8;

/// What the dialog says about the backup it will restore.
pub(super) struct Info {
    ago: String,
    paths: Vec<String>,
    legacy: bool,
}

impl HubView {
    /// Restaurar… on backup `id` of the list the page holds.
    pub fn open_restore(&mut self, id: &str, cx: &mut Context<Self>) {
        let Load::Ready(list) = &self.backups.list else {
            return;
        };
        let row = rows(list, unix_now()).into_iter().find(|r| r.id == id);
        let Some((backup, row)) = list.iter().find(|b| b.id == id).zip(row) else {
            return;
        };
        let info = Info {
            ago: row.ago.unwrap_or_default(),
            paths: backup.paths.clone(),
            legacy: backup.legacy,
        };
        self.open_with(
            Kind::Restore,
            Default::default(),
            Job::tty(hub_backups::restore(id)),
            cx,
        );
        if let Some(d) = &mut self.dialog {
            d.restore = Some(info);
        }
    }

    /// A key on a destructive dialog: Enter acts on the focused button, Tab moves.
    pub fn dialog_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(d) = self.dialog.as_mut().filter(|d| d.kind == Kind::Restore) else {
            return;
        };
        match key {
            "tab" => d.confirm_focused = !d.confirm_focused,
            "enter" if d.confirm_focused => return self.confirm(cx),
            "enter" => return self.close_dialog(cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn restore_preview(
        &self,
        body: Div,
        d: &super::Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(info) = &d.restore else { return body };
        let contains = match info.legacy {
            true => t("hub.restore.unlisted"),
            false => counted("hub.restore.contains", info.paths.len()),
        };
        let more = info.paths.len().saturating_sub(SHOWN);
        let mut list = div().flex().flex_col().gap(px(2.));
        for path in info.paths.iter().take(SHOWN) {
            list = list.child(path.clone());
        }
        if more > 0 {
            let n = more.to_string();
            list = list.child(t_with("hub.restore.more", &[("count", &n)]));
        }
        body.child(title(t_with("hub.restore.title", &[("time", &info.ago)])))
            .child(muted(t("hub.restore.lede"), c))
            .child(muted(contains, c))
            .children((!info.paths.is_empty()).then(|| mono_list(list, c)))
            .child(muted(t("hub.restore.note"), c))
            .child(ringed(
                t("hub.restore.confirm"),
                Some(d.confirm_focused),
                c,
                cx,
            ))
    }

    pub(super) fn restore_done(
        &self,
        body: Div,
        phase: &Phase,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let output = match phase {
            Phase::Done(out) => out.output(),
            _ => String::new(),
        };
        let open = self.dialog.as_ref().is_some_and(|d| d.details);
        body.child(title(t("hub.restore.done")))
            .child(muted(t("hub.restore.done_note"), c))
            .child(details(&output, open, c, cx))
            .child(close_row(None, c, cx))
    }
}

fn mono_list(list: Div, c: &'static Colors) -> Div {
    mono(String::new(), c).child(list)
}
