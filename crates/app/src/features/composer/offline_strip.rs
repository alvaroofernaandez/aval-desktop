//! "Reconectando con aval · tu mensaje espera": the warn strip above the text while
//! the core link is down.

use aval_desktop_core::i18n::t;
use gpui::{IntoElement, div, prelude::*, px};

use crate::assets::Icon;
use crate::theme::colors::Colors;

pub fn view(c: &'static Colors) -> impl IntoElement {
    div().h(px(22.)).flex().items_center().child(
        div()
            .h(px(20.))
            .px(px(7.))
            .rounded(px(6.))
            .bg(c.warn_bg)
            .text_color(c.warn)
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .line_height(px(16.))
            .child(Icon::LoaderCircle.view(12.).text_color(c.warn))
            .child(t("composer.offline")),
    )
}
