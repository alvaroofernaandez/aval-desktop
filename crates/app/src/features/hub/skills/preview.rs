//! The switches of Skills y herramientas: the "¿Desactivar X?" preview, the write that runs
//! after its confirm, and Comprobar costes. A write goes through the owned terminal like every
//! hub write; the lists are read again after exit 0.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_skills::{
    self, Cost, Preview, SkillScope, SkillState, Target, ToolScope, parse_mcp, percent, thousands,
    toggle_args,
};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{
    Context, Div, FontWeight, KeyDownEvent, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::{MONO, Probe, Receipt, Tab};
use crate::features::hub::runner::Job;
use crate::features::hub::shell::HubView;
use crate::theme::colors::Colors;

impl HubView {
    /// The page opened: nothing is pending and the lists are read afresh.
    pub(in crate::features::hub) fn show_skills(&mut self, cx: &mut Context<Self>) {
        self.skills.pending = None;
        self.skills.receipt = None;
        self.skills.probe = Probe::Idle;
        self.read_skills(cx);
    }

    /// A switch was pressed: off asks first, on writes at once, a connector and a skill that
    /// loads only its name do nothing to the CLI.
    pub fn toggle_skill(&mut self, target: Target, cx: &mut Context<Self>) {
        let on = match &target {
            Target::Skill(name) => match &self.skills.skills {
                Load::Ready(s) => {
                    s.skills
                        .iter()
                        .find(|k| &k.name == name)
                        .map(|k| match k.state {
                            SkillState::On => Some(true),
                            SkillState::Off => Some(false),
                            SkillState::NameOnly => None,
                        })
                }
                _ => None,
            },
            Target::Tool(name) => match &self.skills.tools {
                Load::Ready(s) => s
                    .servers
                    .iter()
                    .find(|k| &k.name == name)
                    .map(|k| (k.scope != ToolScope::Connector).then_some(k.enabled)),
                _ => None,
            },
        };
        match on {
            // Unknown row, or one that is read-only text.
            None => {}
            Some(None) => {
                let text = t_with("hub.skills.locked", &[("name", target.name())]);
                self.skills.receipt = Some(Receipt { text, ok: false });
                cx.notify();
            }
            Some(Some(true)) => {
                self.skills.pending = Some(target.clone());
                // A used item opens with Cancelar focused, as a destructive dialog does.
                self.focus_cancel = self.pending_preview().is_some_and(|p| p.used());
                cx.notify();
            }
            Some(Some(false)) => self.write_toggle(target, false, cx),
        }
    }

    pub fn confirm_skill(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.skills.pending.take() {
            self.write_toggle(target, true, cx);
        }
    }

    pub fn cancel_skill(&mut self, cx: &mut Context<Self>) {
        self.skills.pending = None;
        cx.notify();
    }

    /// Esc closes the preview first; true when there was one.
    pub(in crate::features::hub) fn dismiss_skills_preview(
        &mut self,
        cx: &mut Context<Self>,
    ) -> bool {
        let open = self.skills.pending.is_some();
        if open {
            self.cancel_skill(cx);
        }
        open
    }

    fn write_toggle(&mut self, target: Target, off: bool, cx: &mut Context<Self>) {
        let job = Job::tty(toggle_args(&target, off));
        let job = match &self.folder {
            Some(folder) => job.cwd(folder),
            None => job,
        };
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| view.written(&target, off, out, cx));
        })
        .detach();
    }

    /// The CLI ended: exit 0 says what changed and reads again; anything else says it failed.
    fn written(&mut self, target: &Target, off: bool, out: Outcome, cx: &mut Context<Self>) {
        if !out.ok() {
            tracing::warn!("hub: skills write failed: {:?}", out.code);
            let text = format!("{} {}", t("hub.skills.write_failed"), target.name());
            self.skills.receipt = Some(Receipt { text, ok: false });
            return cx.notify();
        }
        let key = if off {
            "hub.skills.off.done"
        } else {
            "hub.skills.on.done"
        };
        let mut text = t_with(key, &[("name", target.name())]);
        // Claude Code reads a tool's switch when it starts.
        if matches!(target, Target::Tool(_)) {
            text = format!("{text}. {}", t("hub.skills.restart"));
        }
        self.skills.receipt = Some(Receipt { text, ok: true });
        self.read_skills(cx);
    }

    /// Comprobar costes: `aval mcp --probe` as a Plain read. A failure keeps the table.
    pub fn probe_costs(&mut self, cx: &mut Context<Self>) {
        if matches!(self.skills.probe, Probe::Running | Probe::Done) {
            return;
        }
        self.skills.probe = Probe::Running;
        self.skills.receipt = None;
        let job = Job::plain(hub_skills::read_mcp_args(true));
        let job = match &self.folder {
            Some(folder) => job.cwd(folder),
            None => job,
        };
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move {
            let out = runner(&job);
            match out.ok() {
                true => parse_mcp(&out.stdout),
                false => Err(out.output().trim().to_string()),
            }
        });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                match read {
                    Ok(tools) => {
                        let known = |c: &Cost| matches!(c, Cost::Known { .. });
                        let n = tools.servers.iter().filter(|t| known(&t.cost)).count();
                        let mut text = t_with("hub.skills.probed_n", &[("count", &n.to_string())]);
                        if tools
                            .servers
                            .iter()
                            .any(|t| t.scope == ToolScope::Connector)
                        {
                            text = format!("{text} {}", t("hub.skills.probed_connector"));
                        }
                        view.skills.receipt = Some(Receipt { text, ok: true });
                        view.skills.tools = Load::Ready(tools);
                        view.skills.probe = Probe::Done;
                    }
                    Err(why) => {
                        tracing::warn!("hub: probe failed: {why}");
                        view.skills.probe = Probe::Failed;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// What the preview of the pending item shows; none when nothing is pending.
    fn pending_preview(&self) -> Option<Preview> {
        match self.skills.pending.as_ref()? {
            Target::Skill(name) => match &self.skills.skills {
                Load::Ready(s) => hub_skills::skill_preview(s, name),
                _ => None,
            },
            Target::Tool(name) => match &self.skills.tools {
                Load::Ready(s) => hub_skills::tool_preview(s, name),
                _ => None,
            },
        }
    }

    /// The line under the tabs: what the last switch or probe did, or that the probe failed.
    pub(super) fn skills_notice(&self, c: &'static Colors) -> Option<Div> {
        let line = |text: String, fg, bg| {
            div()
                .px(px(10.))
                .py(px(6.))
                .rounded(px(8.))
                .bg(bg)
                .text_color(fg)
                .child(text)
        };
        if self.skills.probe == Probe::Failed {
            return Some(line(t("hub.skills.probe_failed"), c.warn, c.warn_bg));
        }
        let receipt = self.skills.receipt.as_ref()?;
        Some(match receipt.ok {
            true => line(receipt.text.clone(), c.ok, c.ok_bg),
            false => line(receipt.text.clone(), c.muted, c.sel),
        })
    }

    /// The button of Comprobar costes and what it says while it runs.
    pub(super) fn probe_row(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let probe = self.skills.probe;
        let label = t(match probe {
            Probe::Done => "hub.skills.probed",
            _ => "hub.skills.probe",
        });
        let button = div()
            .id("hub-skills-probe")
            .role(Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(px(32.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(if probe == Probe::Done { c.muted } else { c.fg })
            .child(label);
        let button = match probe {
            Probe::Idle | Probe::Failed => button
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(|this, _, _, cx| this.probe_costs(cx))),
            Probe::Running | Probe::Done => button.opacity(0.5),
        };
        let help = (probe == Probe::Running).then(|| t("hub.skills.probe_running"));
        div()
            .mb(px(12.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(button)
            .children(help.map(|h| div().text_color(c.muted).child(h)))
    }

    /// The preview over the sheet, with its own scrim.
    pub(in crate::features::hub) fn skills_preview(
        &self,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if self.skills.tab != Tab::Skills && self.skills.tab != Tab::Tools {
            return None;
        }
        let target = self.skills.pending.as_ref()?;
        let preview = self.pending_preview()?;
        let locale = active_locale();
        let used = preview.used();
        let (sub, here, applies) = match target {
            Target::Skill(name) => {
                let here = match &self.skills.skills {
                    Load::Ready(s) => s
                        .skills
                        .iter()
                        .any(|k| &k.name == name && k.scope == SkillScope::Project),
                    _ => false,
                };
                let key = if here {
                    "hub.skills.sub.skill_here"
                } else {
                    "hub.skills.sub.skill_all"
                };
                (t(key), here, false)
            }
            Target::Tool(name) => {
                let runs = match &self.skills.tools {
                    Load::Ready(s) => s.servers.iter().find(|k| &k.name == name),
                    _ => None,
                }
                .map(|k| match k.transport.as_str() {
                    "stdio" => "hub.skills.runs.local",
                    "http" => "hub.skills.runs.web",
                    _ => "hub.skills.runs.claude",
                });
                let runs = runs.map(|k| t(k).to_lowercase()).unwrap_or_default();
                (
                    t_with("hub.skills.sub.tool", &[("runs", &runs)]),
                    true,
                    true,
                )
            }
        };
        let saves = preview.saves.unwrap_or(0);
        let ctx = match target {
            Target::Skill(_) => t("hub.skills.ctx.skills"),
            Target::Tool(_) => t("hub.skills.ctx.mcp"),
        };
        let saved = match preview.saves {
            Some(n) => t_with("hub.skills.fact.saves", &[("pct", &percent(locale, n))]),
            None => t("hub.skills.unmeasured.cell"),
        };
        let uses = t_with(
            "hub.skills.fact.uses",
            &[("count", &thousands(locale, preview.uses))],
        );
        let reach = t(if here {
            "hub.skills.scope.this_project"
        } else {
            "hub.skills.scope.all_projects"
        });
        let cmd = format!("aval {}", toggle_args(target, true).join(" "));
        let mut facts = vec![
            fact("hub.skills.fact.saves.label", saved, c),
            fact("hub.skills.fact.uses.label", uses, c),
            fact("hub.skills.fact.scope.label", reach, c),
        ];
        if applies {
            facts.push(fact(
                "hub.skills.fact.applies.label",
                t("hub.skills.fact.applies"),
                c,
            ));
        }
        let caution = if used {
            let n = preview.uses.to_string();
            Some((c.warn, t_with("hub.skills.used", &[("count", &n)])))
        } else if preview.saves.is_none() {
            Some((c.muted, t("hub.skills.unknown_saving")))
        } else {
            None
        };
        let card = div()
            .id("hub-skills-preview")
            .occlude()
            .role(if used {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(SharedString::from(t_with(
                "hub.skills.off.title",
                &[("name", target.name())],
            )))
            .w(px(520.))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(c.strong)
            .bg(c.raised)
            .child(
                div()
                    .text_size(px(17.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t_with("hub.skills.off.title", &[("name", target.name())])),
            )
            .child(div().text_color(c.muted).child(sub))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_baseline()
                    .child(div().text_color(c.muted).child(ctx))
                    .child(format!(
                        "{} → {}",
                        percent(locale, preview.before),
                        percent(locale, preview.before.saturating_sub(saves))
                    )),
            )
            .children(facts)
            .children(caution.map(|(fg, text)| div().text_color(fg).child(text)))
            .child(div().text_color(c.muted).child(t("hub.skills.undo")))
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c.panel)
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(cmd),
            )
            .child(self.preview_buttons(used, c, cx));
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(c.scrim)
                .child(card),
        )
    }

    /// esc, Cancelar and Desactivar; a used item has Cancelar focused and the red action.
    fn preview_buttons(&self, used: bool, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let cancel = button("hub-skills-cancel", t("hub.run.cancel"), c)
            .track_focus(&self.cancel)
            .when(self.cancel_focused, |b| b.border_2().border_color(c.fg))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    this.cancel_skill(cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| this.cancel_skill(cx)));
        let ok = button("hub-skills-confirm", t("hub.skills.off"), c)
            .on_click(cx.listener(|this, _, _, cx| this.confirm_skill(cx)));
        let ok = match used {
            true => ok.bg(c.fail).text_color(c.on_fail),
            false => ok.bg(c.fg).text_color(c.panel),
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

fn fact(label: &str, value: String, c: &'static Colors) -> Div {
    div()
        .flex()
        .gap(px(10.))
        .child(
            div()
                .w(px(96.))
                .flex_none()
                .text_color(c.muted)
                .child(t(label)),
        )
        .child(value)
}

fn button(id: &'static str, label: String, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(32.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}
