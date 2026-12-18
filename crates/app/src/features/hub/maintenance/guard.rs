//! The Guard level dialog of ModalsDestructive (#47): loosening a rule asks first with
//! Cancelar focused, tightening applies at once, a project-locked rule opens with the
//! primary button disabled. The write runs in the owned terminal (`hub_guard::level_args`).

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_guard::{
    self, Block, Change, Layer, Level, Plan, Preset, PresetPlan, level_args, preset_args,
};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, FontWeight, KeyDownEvent, div, prelude::*, px};

use super::super::guard::lowered;
use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Kind, button, field, mono, muted, title};
use crate::theme::colors::Colors;

impl HubView {
    /// A level button of `rule` was pressed.
    pub fn pick_level(&mut self, rule: &str, to: Level, cx: &mut Context<Self>) {
        let Load::Ready(policy) = &self.guard else {
            return;
        };
        let plan = policy
            .rows
            .iter()
            .find(|r| r.id == rule)
            .and_then(|row| hub_guard::plan(row, to));
        // The floor set has no usable button: a plan that says so is ignored.
        let Some(plan) = plan.filter(|p| p.blocked != Some(Block::Floor)) else {
            return;
        };
        let job = Job::tty(level_args(&plan.rule, plan.to));
        let at_once = plan.change == Change::Tighten;
        self.open_with(Kind::Guard, Default::default(), job, cx);
        if let Some(d) = &mut self.dialog {
            d.guard = Some(plan);
        }
        self.guard_receipt = None;
        self.focus_cancel = true;
        if at_once {
            self.confirm(cx);
        }
    }

    /// A button of Nivel de cuidado was pressed: tightening applies at once, loosening asks.
    pub fn pick_preset(&mut self, to: Preset, cx: &mut Context<Self>) {
        let Load::Ready(policy) = &self.guard else {
            return;
        };
        let from = policy.preset.as_deref().and_then(Preset::parse);
        let plan = hub_guard::preset_plan(from, to);
        if plan.change == Change::Same {
            return;
        }
        self.open_with(
            Kind::Guard,
            Default::default(),
            Job::tty(preset_args(to)),
            cx,
        );
        if let Some(d) = &mut self.dialog {
            d.preset = Some(plan);
        }
        self.guard_receipt = None;
        self.focus_cancel = true;
        if plan.change == Change::Tighten {
            self.confirm(cx);
        }
    }

    /// The write exited 0: say what changed, close the dialog and read the rules again.
    pub(super) fn guard_done(&mut self, cx: &mut Context<Self>) {
        self.guard_receipt = self.dialog.take().and_then(|d| d.guard).map(|p| p.to);
        self.read_guard(cx);
    }

    /// Whether the open dialog is a Guard one that may not run.
    pub(super) fn guard_blocked(&self) -> bool {
        let plan = self.dialog.as_ref().and_then(|d| d.guard.as_ref());
        plan.is_some_and(|p| p.blocked.is_some())
    }

    pub(super) fn preset_preview(
        &self,
        body: Div,
        plan: &PresetPlan,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = t(&format!("hub.guard.preset.{}", plan.to.word()));
        let args = format!("aval {}", preset_args(plan.to).join(" "));
        let body = body
            .child(title(t_with("hub.guard.preset.ask", &[("preset", &name)])))
            .child(muted(t("hub.guard.scope.global"), c))
            .child(muted(t("hub.guard.preset.sets"), c))
            .children(
                (plan.change == Change::Loosen)
                    .then(|| div().text_color(c.warn).child(t("hub.guard.loosens"))),
            )
            .child(muted(t("hub.guard.undo"), c))
            .child(mono(args, c));
        let label = t("hub.guard.preset.apply");
        let red = plan.change == Change::Loosen;
        body.child(self.safe_buttons(label, red, true, c, cx))
    }

    pub(super) fn guard_preview(
        &self,
        body: Div,
        plan: &Plan,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let says = |l: Level| t(&format!("hub.guard.says.{}", l.word()));
        let question = t_with(
            &format!("hub.guard.ask.{}", plan.to.word()),
            &[("what", &lowered(&plan.rule))],
        );
        let scope = match plan.layer {
            Layer::Project => "hub.guard.scope.project",
            _ => "hub.guard.scope.global",
        };
        let args = format!("aval {}", level_args(&plan.rule, plan.to).join(" "));
        let body = body
            .child(title(question))
            .child(muted(t(scope), c))
            .child(field(t("hub.guard.now"), says(plan.from), c));
        let body = match plan.blocked {
            Some(_) => body
                .child(muted(t("hub.guard.locked.title"), c))
                .child(muted(t("hub.guard.locked.lede"), c))
                .child(muted(t("hub.guard.locked.note"), c)),
            None => body
                .child(field(t("hub.guard.after"), says(plan.to), c))
                .children(
                    (plan.change == Change::Loosen)
                        .then(|| div().text_color(c.warn).child(t("hub.guard.loosens"))),
                )
                .child(muted(t("hub.guard.undo"), c))
                .child(mono(args, c)),
        };
        body.child(self.guard_buttons(plan, c, cx))
    }

    /// esc, Cancelar (the focused, safe one) and the action.
    fn guard_buttons(&self, plan: &Plan, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let label = t(&format!("hub.guard.ok.{}", plan.to.word()));
        let red = plan.change == Change::Loosen;
        self.safe_buttons(label, red, plan.blocked.is_none(), c, cx)
    }

    /// esc, the focused Cancelar and the action: red when it destroys, off when it may not run.
    pub(super) fn safe_buttons(
        &self,
        label: String,
        red: bool,
        enabled: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let cancel = button("hub-run-cancel", t("hub.run.cancel"), false, c)
            .track_focus(&self.cancel)
            .when(self.cancel_focused, |b| b.border_2().border_color(c.fg))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    this.close_dialog(cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx)));
        let ok = button("hub-run-confirm", label, true, c).font_weight(FontWeight::MEDIUM);
        let ok = match (enabled, red) {
            (false, _) => ok.opacity(0.5),
            (true, true) => ok
                .bg(c.fail)
                .text_color(c.on_fail)
                .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
            (true, false) => ok.on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
        };
        div()
            .flex()
            .gap(px(8.))
            .items_center()
            .justify_end()
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(t("hub.run.esc")),
            )
            .child(cancel)
            .child(ok)
    }
}
