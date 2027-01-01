//! Guard (#47): the 11 rules with their level and who sets it, the protected files, the
//! allow-list and the last block. A level button opens the dialog of `maintenance/guard.rs`;
//! nothing is written from here.

use aval_desktop_core::hub::{Load, checked_ago};
use aval_desktop_core::hub_guard::{Block, Layer, Level, Policy, Preset, Row, blocked, tilde};
use aval_desktop_core::i18n::{has_key, t, t_with};
use gpui::{Context, Div, FontWeight, Role, SharedString, Window, div, prelude::*, px};

use super::reads;
use super::shell::HubView;
use crate::assets::Icon;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

pub(super) const MONO: &str = "JetBrains Mono";

/// The copy of a rule; one the board does not draw shows its id.
pub(super) fn meaning(id: &str) -> String {
    let key = format!("hub.guard.rule.{id}");
    match has_key(&key) {
        true => t(&key),
        false => id.to_string(),
    }
}

/// `meaning` with its first letter lowered, to sit inside a question.
pub fn lowered(id: &str) -> String {
    let text = meaning(id);
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn level_word(level: Level) -> String {
    t(&format!("hub.guard.level.{}", level.word()))
}

fn layer_word(layer: Layer) -> String {
    t(match layer {
        Layer::BuiltIn => "hub.guard.layer.builtin",
        Layer::Global => "hub.guard.layer.global",
        Layer::Project => "hub.guard.layer.project",
    })
}

impl HubView {
    /// Reads `guard.levels` in the background; the page shows a placeholder meanwhile. The
    /// probed command is asked again, since the rules may have changed.
    pub fn read_guard(&mut self, cx: &mut Context<Self>) {
        self.guard = Load::Loading;
        self.probe_now(cx);
        let reads = self.reads.clone();
        let task = cx.background_spawn(async move { reads::guard(&reads) });
        cx.spawn(async move |this, cx| {
            let guard = task.await;
            let _ = this.update(cx, |view, cx| {
                view.guard = guard;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn guard_page(
        &self,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let policy = match &self.guard {
            Load::Loading => return div().text_color(c.muted).child("…"),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-guard", Self::read_guard, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(policy) if policy.rows.is_empty() => return muted("hub.guard.nodata"),
            Load::Ready(policy) => policy,
        };
        let mut head = div().flex().flex_col().gap(px(6.));
        if let Some(receipt) = self.guard_receipt {
            let key = format!("hub.guard.saved.{}", receipt.word());
            head = head.child(div().text_color(c.ok).child(t(&key)));
        }
        let table = div()
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(t("hub.guard.col.rule")),
            )
            .children(policy.rows.iter().map(|row| self.rule_row(row, c, cx)));
        div().flex().flex_col().gap(px(12.)).child(head).child(
            div()
                .flex()
                .gap(px(12.))
                .items_start()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(self.preset_card(policy, c, cx))
                        .child(table),
                )
                .child(side(policy, c).child(self.probe_card(window, c))),
        )
    }

    /// Nivel de cuidado: the three presets and the floor note.
    fn preset_card(&self, policy: &Policy, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let now = policy.preset.as_deref().and_then(Preset::parse);
        let buttons = Preset::ALL.map(|to| {
            let on = now == Some(to);
            let label = t(&format!("hub.guard.preset.{}", to.word()));
            div()
                .id(SharedString::from(format!("guard-preset-{}", to.word())))
                .role(Role::Button)
                .aria_label(SharedString::from(label.clone()))
                .h(px(22.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .when(on, |d| d.bg(c.sel).text_color(c.fg))
                .when(!on, |d| {
                    d.text_color(c.muted)
                        .hover(|s| s.bg(c.hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_preset(to, cx)))
                })
                .child(label)
        });
        div()
            .h(px(96.))
            .flex_none()
            .px(px(16.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(
                div()
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(t("hub.guard.preset")),
                    )
                    .child(group(c).children(buttons))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .flex()
                            .justify_end()
                            .child(t("hub.guard.preset.hint")),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(Icon::ShieldCheck.view(12.).text_color(c.muted).mt(px(2.)))
                    .child(div().flex_1().min_w_0().child(t("hub.guard.floor_note"))),
            )
    }

    /// The read failed: what core said and a Reintentar that reads again.
    pub(super) fn read_failed(
        &self,
        why: &str,
        id: &'static str,
        retry: fn(&mut Self, &mut Context<Self>),
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_color(c.fail).child(t("hub.read_failed")))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(why.to_string()),
            )
            .child(
                div()
                    .id(id)
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("hub.retry")))
                    .h(px(28.))
                    .w(px(96.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .hover(|s| s.bg(c.hover))
                    .on_click(cx.listener(move |this, _, _, cx| retry(this, cx)))
                    .child(t("hub.retry")),
            )
    }

    fn rule_row(&self, row: &Row, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let locked = row.layer == Layer::Project;
        let levels = Level::ALL.map(|to| {
            let on = row.level == to;
            let floor = blocked(&row.id, row.layer, to) == Some(Block::Floor);
            let id = format!("guard-{}-{}", row.id, to.word());
            let rule = row.id.clone();
            let tip = match (locked, floor) {
                (true, _) => t("hub.guard.tip.locked"),
                (_, true) => t("hub.guard.tip.floor"),
                _ => String::new(),
            };
            div()
                .id(SharedString::from(id))
                .role(Role::Button)
                .aria_label(SharedString::from(level_word(to)))
                .aria_description(SharedString::from(tip))
                .h(px(22.))
                .px(px(7.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .when(on, |d| d.bg(c.sel).text_color(c.fg))
                .when(!on, |d| d.text_color(c.muted))
                .when((floor || locked) && !on, |d| d.opacity(0.4))
                .when(!floor && !on, |d| {
                    d.hover(|s| s.bg(c.hover))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_level(&rule, to, cx)))
                })
                .child(level_word(to))
        });
        let mut line = div()
            .h(px(34.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .child(meaning(&row.id)),
            )
            .child(
                div()
                    .w(px(72.))
                    .flex_none()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(layer_word(row.layer)),
            )
            .child(
                div()
                    .w(px(14.))
                    .flex_none()
                    .children(locked.then(|| Icon::Lock.view(14.).text_color(c.warn))),
            )
            .child(group(c).children(levels));
        if locked {
            line = line.text_color(c.fg);
        }
        let mut cell = div()
            .px(px(12.))
            .border_t_1()
            .border_color(c.border)
            .flex()
            .flex_col()
            .child(line);
        if locked {
            cell = cell.child(
                div()
                    .h(px(24.))
                    .mb(px(8.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.panel)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(Icon::Lock.view(12.).text_color(c.warn))
                    .child(div().child(t("hub.guard.locked")))
                    .child(
                        div()
                            .ml_auto()
                            .font_family(MONO)
                            .child(".aval/guard.policy"),
                    ),
            );
        }
        cell
    }
}

/// The bordered strip the level and preset buttons sit in.
fn group(c: &'static Colors) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
}

/// The right column: protected files, allowed commands, the last block. Each hides when
/// core sent nothing for it.
fn side(policy: &Policy, c: &'static Colors) -> Div {
    let home = std::env::var("HOME").unwrap_or_default();
    let panel = |title: &str, note: Option<&str>| {
        let head = div().font_weight(FontWeight::SEMIBOLD).child(t(title));
        let note = note.map(|n| div().text_size(px(12.)).text_color(c.muted).child(t(n)));
        div()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(head)
            .children(note)
    };
    let mono = |text: String| {
        div()
            .font_family(MONO)
            .text_size(px(12.))
            .overflow_hidden()
            .child(text)
    };
    let mut col = div().w(px(324.)).flex_none().flex().flex_col().gap(px(8.));
    if !policy.protected.is_empty() {
        let globs = policy.protected.iter().map(|g| mono(tilde(g, &home)));
        col = col
            .child(panel("hub.guard.protected", Some("hub.guard.protected.note")).children(globs));
    }
    if !policy.allowed.is_empty() {
        let cmds = policy.allowed.iter().cloned().map(mono);
        col = col.child(panel("hub.guard.allowed", Some("hub.guard.allowed.note")).children(cmds));
    }
    if let Some(last) = &policy.last {
        let ago = checked_ago(Some(&last.time), unix_now())
            .map(|a| t_with("hub.guard.ago", &[("time", &a)]));
        let chip = div()
            .px(px(8.))
            .rounded(px(9.))
            .text_size(px(11.))
            .text_color(c.fail)
            .bg(c.fail_bg)
            .child(t("hub.guard.blocked"));
        col = col.child(
            panel("hub.guard.last", None)
                .children(ago.map(|a| div().text_size(px(11.)).text_color(c.muted).child(a)))
                .child(mono(last.command.clone()))
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .child(chip)
                        .child(meaning(&last.rule)),
                ),
        );
    }
    col
}
