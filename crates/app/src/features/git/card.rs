//! The commit card, as the Git board draws it: the four phases in a row, the
//! title and body of the phase and its buttons. It holds the commit; the
//! window runs what the buttons emit.

use aval_desktop_core::git::{Commit, Phase, files_text};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    ClickEvent, Context, EventEmitter, FontWeight, IntoElement, Render, Role, SharedString, Window,
    div, prelude::*, px,
};

use crate::features::keys::kbd;
use crate::theme::colors::Colors;
use crate::theme::palette;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardEvent {
    /// Esc or Cancelar on the preview.
    Cancel,
    /// Enter or "Hacer commit de N archivos".
    Run,
    /// The hash after a commit, git's output after a failure.
    Copy(String),
    Close,
}

impl EventEmitter<CardEvent> for CardView {}

pub struct CardView {
    pub commit: Commit,
    pub theme: Theme,
}

/// The phase the row of phases marks: the preview and its decision are one card.
fn marked(phase: &Phase) -> usize {
    match phase {
        Phase::Preview => 0,
        Phase::Run => 2,
        Phase::Done(_) | Phase::Failed(_) => 3,
    }
}

impl Render for CardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let card = self.commit.card();
        let files = files_text(self.commit.totals.files);
        let mut buttons = div().flex().gap(px(8.)).justify_end();
        match &self.commit.phase {
            Phase::Preview => {
                buttons = buttons
                    .child(
                        button("git-cancel", t("git.commit.cancel"), "Esc", false, c).on_click(
                            cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CardEvent::Cancel)),
                        ),
                    )
                    .child(
                        button(
                            "git-run",
                            t_with("git.commit.confirm", &[("files", &files)]),
                            "\u{21b5}",
                            true,
                            c,
                        )
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CardEvent::Run))),
                    );
            }
            Phase::Run => {}
            done => {
                let (label, copy) = match done {
                    Phase::Done(hash) => (t("git.commit.copy_hash"), hash.clone()),
                    _ => (t("git.commit.copy_output"), card.body.clone()),
                };
                buttons = buttons
                    .child(
                        button("git-copy", label, "", false, c).on_click(cx.listener(
                            move |_, _: &ClickEvent, _, cx| cx.emit(CardEvent::Copy(copy.clone())),
                        )),
                    )
                    .child(
                        button("git-close-card", t("git.commit.close"), "", true, c).on_click(
                            cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(CardEvent::Close)),
                        ),
                    );
            }
        }
        let failed = matches!(self.commit.phase, Phase::Failed(_));
        div()
            .id("git-card")
            .role(Role::Dialog)
            .aria_label(SharedString::from(card.title.clone()))
            .w(px(420.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.strong)
            .bg(c.raised)
            .text_color(c.fg)
            .child(phases(marked(&self.commit.phase), c))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(SharedString::from(card.title)),
            )
            .child(
                div()
                    .text_color(if failed { c.fail } else { c.muted })
                    .when(failed, |d| d.font_family("JetBrains Mono"))
                    .child(SharedString::from(card.body)),
            )
            .child(buttons)
    }
}

/// "Vista previa › Decidir › Ejecutar › Resultado", the current one in full ink.
fn phases(at: usize, c: &'static Colors) -> impl IntoElement {
    let names = [
        "git.phase.preview",
        "git.phase.decide",
        "git.phase.run",
        "git.phase.result",
    ];
    let mut row = div().flex().gap(px(6.)).text_size(px(11.));
    for (i, key) in names.into_iter().enumerate() {
        if i > 0 {
            row = row.child(div().text_color(c.muted).child("\u{203a}"));
        }
        let ink = if i == at { c.fg } else { c.muted };
        row = row.child(div().text_color(ink).child(SharedString::from(t(key))));
    }
    row
}

fn button(
    id: &'static str,
    label: String,
    key: &str,
    primary: bool,
    c: &'static Colors,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(if primary { c.strong } else { c.border })
        .bg(if primary { c.sel } else { c.raised })
        .hover(|s| s.bg(c.hover))
        .child(SharedString::from(label))
        .when(!key.is_empty(), |d| d.child(kbd(key, false, c)))
}
