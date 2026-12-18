//! Restaurar…: names what `aval restore <id>` will overwrite and asks first, through the
//! same Destroy dialog as the other no-undo actions: Cancelar has the focus.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::shell::HubView;
use super::{counted, mono, muted};
use crate::theme::colors::Colors;

/// Paths listed before "y N más".
const SHOWN: usize = 8;

/// What the dialog says about the backup it will restore.
pub(super) struct Info {
    paths: Vec<String>,
    legacy: bool,
}

impl HubView {
    /// Restaurar… on backup `id` of the list the page holds.
    pub fn open_restore(&mut self, id: &str, cx: &mut Context<Self>) {
        let Load::Ready(list) = &self.backups.list else {
            return;
        };
        let Some(backup) = list.iter().find(|b| b.id == id) else {
            return;
        };
        let info = Info {
            paths: backup.paths.clone(),
            legacy: backup.legacy,
        };
        self.open_destroy(Destroy::Restore(id.to_string()), cx);
        if let Some(d) = &mut self.dialog {
            d.restore = Some(info);
        }
    }

    /// What the copy holds, under the lede of its Destroy dialog.
    pub(super) fn restore_contents(&self, body: Div, info: &Info, c: &'static Colors) -> Div {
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
        body.child(muted(contains, c))
            .children((!info.paths.is_empty()).then(|| mono_list(list, c)))
            .child(muted(t("hub.restore.note"), c))
    }
}

fn mono_list(list: Div, c: &'static Colors) -> Div {
    mono(String::new(), c).child(list)
}
