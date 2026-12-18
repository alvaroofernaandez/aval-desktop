//! The switches of Skills y herramientas: the "¿Desactivar X?" preview, the write that runs
//! after its confirm, and Comprobar costes. A write goes through the owned terminal like every
//! hub write; the lists are read again after exit 0.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_relay;
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_skills::{
    self, Cost, Preview, SkillState, Target, ToolScope, parse_mcp, percent, thousands, toggle_args,
};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{
    Context, Div, FontWeight, KeyDownEvent, Role, SharedString, Stateful, div, pattern_slash,
    prelude::*, px, relative,
};

use super::{MONO, Probe, Receipt, Tab};
use crate::assets::Icon;
use crate::features::hub::runner::Job;
use crate::features::hub::shell::HubView;
use crate::features::keys::kbd;
use crate::theme::colors::Colors;

impl HubView {
    /// The page opened: nothing is pending and the lists are read afresh.
    pub(in crate::features::hub) fn show_skills(&mut self, cx: &mut Context<Self>) {
        self.skills.pending = None;
        self.skills.receipt = None;
        self.skills.probe = Probe::Idle;
        self.read_skills(cx);
    }

    /// Whether the row is on: none for an unknown row, `Some(None)` for one that is locked or
    /// read-only text (a connector, a skill that loads only its name).
    fn is_on(&self, target: &Target) -> Option<Option<bool>> {
        match target {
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
        }
    }

    /// A switch was pressed: either way asks first; a connector and a skill that loads only
    /// its name do nothing to the CLI.
    pub fn toggle_skill(&mut self, target: Target, cx: &mut Context<Self>) {
        match self.is_on(&target) {
            // Unknown row.
            None => {}
            Some(None) => {
                let text = t_with("hub.skills.locked", &[("name", target.name())]);
                self.skills.receipt = Some(Receipt { text, ok: false });
                cx.notify();
            }
            Some(Some(on)) => {
                self.skills.pending = Some(target);
                // Switching a used item off opens with Cancelar focused, as a destructive dialog does.
                self.focus_cancel = on && self.pending_preview().is_some_and(|p| p.used());
                cx.notify();
            }
        }
    }

    pub fn confirm_skill(&mut self, cx: &mut Context<Self>) {
        if let Some(target) = self.skills.pending.take() {
            let off = self.is_on(&target) == Some(Some(true));
            self.write_toggle(target, off, cx);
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

    /// The line beside the probe button: what the last switch or probe did, that the probe
    /// runs or failed; none when there is nothing to say.
    pub(super) fn skills_notice(&self, c: &'static Colors) -> Option<Div> {
        let pill = |text: String, fg, bg| {
            div()
                .h(px(24.))
                .max_w_full()
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(12.))
                .bg(bg)
                .text_color(fg)
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(12.))
                .child(text)
        };
        match self.skills.probe {
            Probe::Failed => return Some(pill(t("hub.skills.probe_failed"), c.warn, c.warn_bg)),
            Probe::Running => {
                return Some(
                    div()
                        .text_color(c.muted)
                        .child(t("hub.skills.probe_running")),
                );
            }
            _ => {}
        }
        let receipt = self.skills.receipt.as_ref()?;
        Some(match receipt.ok {
            true => pill(receipt.text.clone(), c.ok, c.ok_bg),
            false => pill(receipt.text.clone(), c.muted, c.sel),
        })
    }

    /// The button of Comprobar costes.
    pub(super) fn probe_button(&self, c: &'static Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let probe = self.skills.probe;
        let label = t(match probe {
            Probe::Done => "hub.skills.probed",
            _ => "hub.skills.probe",
        });
        let fg = if probe == Probe::Done { c.muted } else { c.fg };
        let button = div()
            .id("hub-skills-probe")
            .role(Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .child(Icon::Gauge.view(14.).text_color(fg))
            .child(label);
        match probe {
            Probe::Idle | Probe::Failed => button
                .hover(|s| s.bg(c.hover))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.probe_costs(cx))),
            Probe::Running | Probe::Done => button.opacity(0.5),
        }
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
        let turning_off = self.is_on(target) == Some(Some(true));
        let used = turning_off && preview.used();
        let (sub, here, applies) = match target {
            Target::Skill(_) => {
                let key = if preview.project {
                    "hub.skills.sub.skill_here"
                } else {
                    "hub.skills.sub.skill_all"
                };
                (t(key), preview.project, false)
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
        // Off frees the item's tokens; on takes them.
        let (moved, after) = match turning_off {
            true => {
                let saves = preview.saves.unwrap_or(0);
                (preview.saves, preview.before.saturating_sub(saves))
            }
            false => (preview.costs, preview.before + preview.costs.unwrap_or(0)),
        };
        let ctx = match target {
            Target::Skill(_) => t("hub.skills.ctx.skills"),
            Target::Tool(_) => t("hub.skills.ctx.mcp"),
        };
        let saved = match moved {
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
        let mut facts = vec![
            fact(
                match turning_off {
                    true => "hub.skills.fact.saves.label",
                    false => "hub.skills.fact.costs.label",
                },
                saved,
                c,
            ),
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
        let title_key = match turning_off {
            true => "hub.skills.off.title",
            false => "hub.skills.on.title",
        };
        let title = t_with(title_key, &[("name", target.name())]);
        let home = std::env::var("HOME").unwrap_or_default();
        let project = self
            .folder
            .as_ref()
            .map(|f| hub_relay::tilde(&f.to_string_lossy(), &home));
        let details = hub_skills::details(target, turning_off, &preview, project.as_deref());
        let tile = div()
            .size(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.))
            .bg(if used { c.warn_bg } else { c.sel })
            .child(
                if used {
                    Icon::TriangleAlert
                } else {
                    Icon::Power
                }
                .view(16.)
                .text_color(if used { c.warn } else { c.fg }),
            );
        let header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(tile)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(16.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(c.muted)
                            .child(sub),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(t("hub.skills.chip.preview")),
            );
        // The part that stays is solid; the part that moves is hatched, in warn when it was used.
        let (keep, cut) = hub_skills::meter(preview.before, after);
        let hatch = if used { c.warn } else { c.strong };
        let meter = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(div().flex_1().text_color(c.muted).child(ctx))
                    .child(div().font_family(MONO).child(format!(
                        "{} → {}",
                        percent(locale, preview.before),
                        percent(locale, after)
                    ))),
            )
            .child(
                div()
                    .h(px(8.))
                    .flex()
                    .overflow_hidden()
                    .rounded(px(4.))
                    .bg(c.sel)
                    .child(div().h_full().w(relative(keep / 100.)).bg(c.fg))
                    .child(
                        div()
                            .h_full()
                            .w(relative(cut / 100.))
                            .bg(pattern_slash(hatch, 3., 6.)),
                    ),
            );
        let unknown = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(c.muted)
            .child(Icon::Gauge.view(14.))
            .child(t("hub.skills.unknown_saving"));
        let change = if moved.is_some() {
            Some(meter)
        } else if turning_off {
            Some(unknown)
        } else {
            None
        };
        let warn_box = div()
            .p(px(8.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .bg(c.warn_bg)
            .text_size(px(12.))
            .line_height(px(17.))
            .child(Icon::TriangleAlert.view(14.).text_color(c.warn))
            .child(div().flex_1().min_w_0().child(t_with(
                "hub.skills.used",
                &[("count", &thousands(locale, preview.uses))],
            )));
        let undo = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(c.muted)
            .child(Icon::Undo2.view(14.).text_color(c.ok))
            .child(t(match turning_off {
                true => "hub.skills.undo",
                false => "hub.skills.undo.on",
            }));
        let card = div()
            .id("hub-skills-preview")
            .occlude()
            .role(if used {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(SharedString::from(title))
            .w(px(540.))
            .p(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_size(px(12.))
            .child(header)
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("hub.skills.what_changes")),
            )
            .children(change)
            .child(div().flex().flex_col().gap(px(2.)).children(facts))
            .children(used.then_some(warn_box))
            .child(undo)
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .flex()
                    .flex_col()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.panel)
                    .font_family(MONO)
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(c.muted)
                    .children(details.into_iter().map(|l| div().truncate().child(l))),
            )
            .child(self.preview_buttons(turning_off, used, c, cx));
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
    fn preview_buttons(
        &self,
        turning_off: bool,
        used: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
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
        let ok = button(
            "hub-skills-confirm",
            t(match turning_off {
                true => "hub.skills.off",
                false => "hub.skills.on",
            }),
            c,
        )
        .on_click(cx.listener(|this, _, _, cx| this.confirm_skill(cx)));
        let ok = match used {
            true => ok.bg(c.fail).text_color(c.on_fail),
            false => ok.bg(c.fg).text_color(c.panel),
        };
        div()
            .mt(px(4.))
            .flex()
            .gap(px(12.))
            .items_center()
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(kbd(t("hub.run.esc"), false, c))
                    .child(t("hub.skills.esc.cancel")),
            )
            .child(cancel)
            .child(ok)
    }
}

fn fact(label: &str, value: String, c: &'static Colors) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(18.))
        .child(
            div()
                .w(px(72.))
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
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}
