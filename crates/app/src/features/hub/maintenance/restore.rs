//! Restaurar…: what `aval restore <id>` puts back, as the HubBackups board draws it. The same
//! Destroy dialog as the other actions, with Cancelar focused.

use aval_desktop_core::hub::{Load, checked_ago};
use aval_desktop_core::hub_backups::{origin_key, size_text};
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::shell::HubView;
use super::ask::row;
use super::{MONO, counted};
use crate::assets::Icon;
use crate::features::app_life::updater::unix_now;
use crate::features::dialogs::view::{Look, Safety, heading, safety, tile};
use crate::theme::colors::Colors;

/// Paths listed before "y N más".
const SHOWN: usize = 3;

/// What the dialog says about the backup it will restore.
pub(super) struct Info {
    ago: Option<String>,
    /// What made it, in plain words.
    by: Option<String>,
    /// "212 archivos · 1 MB".
    holds: String,
    paths: Vec<String>,
    legacy: bool,
}

impl HubView {
    /// Restaurar… on backup `id` of the list the page holds.
    pub fn open_restore(&mut self, id: &str, cx: &mut Context<Self>) {
        let Load::Ready(list) = &self.backups.list else {
            return;
        };
        let Some(b) = list.iter().find(|b| b.id == id) else {
            return;
        };
        let files = counted("hub.backups.files", b.paths.len());
        let origin = b.origin.as_deref().filter(|o| !o.is_empty());
        let info = Info {
            ago: match b.legacy {
                true => None,
                false => checked_ago(Some(&b.time), unix_now()),
            },
            by: origin.map(|o| origin_key(o).map_or_else(|| o.to_string(), t)),
            holds: match b.size {
                Some(size) => format!("{files} · {}", size_text(size)),
                None => files,
            },
            paths: b.paths.clone(),
            legacy: b.legacy,
        };
        self.open_destroy(Destroy::Restore(id.to_string()), cx);
        if let Some(d) = &mut self.dialog {
            d.restore = Some(info);
        }
    }

    pub(super) fn restore_preview(
        &self,
        body: Div,
        id: &str,
        info: Option<&Info>,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let title = match info.and_then(|i| i.ago.as_deref()) {
            Some(ago) => t_with("hub.restore.title", &[("time", ago)]),
            None => t_with("hub.restore.title_id", &[("name", id)]),
        };
        let lede = match info.and_then(|i| i.by.as_deref()) {
            Some(by) => t_with("hub.restore.by", &[("origin", by)]),
            None => t("hub.restore.by_unknown"),
        };
        let tile = tile(Icon::ArchiveRestore, c.fg, c.raised)
            .border_1()
            .border_color(c.border);
        let known = info.filter(|i| !i.legacy);
        let safe = Safety::Undoable(t("hub.restore.safe"));
        body.child(heading(tile, &title, &lede, c))
            .child(match known {
                Some(_) => t("hub.restore.lede"),
                None => t("hub.restore.unlisted"),
            })
            .children(known.filter(|i| !i.paths.is_empty()).map(|i| holds(i, c)))
            .children(known.map(|_| {
                let folder = format!("~/.aval-backup/{id}");
                row(&t("hub.restore.folder"), &folder, c)
            }))
            .child(safety(&safe, c).text_color(c.ok))
            .child(self.ask_footer(&t("hub.restore.confirm"), Look::Solid, c, cx))
    }
}

/// How much the copy holds and its first files.
fn holds(info: &Info, c: &'static Colors) -> Div {
    let more = info.paths.len().saturating_sub(SHOWN);
    let note = |text: String| div().font_family("Inter").text_color(c.muted).child(text);
    let paths = info.paths.iter().take(SHOWN);
    div()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
        .font_family(MONO)
        .text_size(px(12.))
        .line_height(px(18.))
        .child(note(info.holds.clone()))
        .children(paths.map(|p| div().truncate().child(p.clone())))
        .children((more > 0).then(|| {
            let n = more.to_string();
            note(t_with("hub.restore.more", &[("count", &n)]))
        }))
}
