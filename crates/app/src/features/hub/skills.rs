//! Skills y herramientas (#51): the skills and the tools of other apps with what each costs
//! in every conversation. Both lists come from `aval skills --json` and `aval mcp --json`
//! run as Plain reads in the hub runner; opening the page writes nothing.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_skills::{
    self, Cost, Skill, SkillScope, SkillState, Skills, Target, Tool, ToolScope, Tools, parse_mcp,
    parse_skills, percent, thousands,
};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};

use super::maintenance::counted;
use super::overview::placeholder;
use super::runner::Job;
use super::shell::HubView;
use crate::theme::colors::Colors;

mod preview;

const MONO: &str = "JetBrains Mono";

/// The two tabs of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Skills,
    Tools,
}

/// How Comprobar costes stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Idle,
    Running,
    /// Measured: the button reads "Costes comprobados".
    Done,
    /// It failed; the previous table stays and a warn line says so.
    Failed,
}

/// The line under the table after a switch or a probe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub text: String,
    pub ok: bool,
}

/// What the page has read so far.
pub struct SkillsPage {
    pub tab: Tab,
    pub skills: Load<Skills>,
    pub tools: Load<Tools>,
    /// The item whose "¿Desactivar X?" preview is open.
    pub pending: Option<Target>,
    pub probe: Probe,
    pub receipt: Option<Receipt>,
}

impl SkillsPage {
    pub fn unread() -> SkillsPage {
        SkillsPage {
            tab: Tab::Skills,
            skills: Load::Loading,
            tools: Load::Loading,
            pending: None,
            probe: Probe::Idle,
            receipt: None,
        }
    }
}

impl HubView {
    /// Reads both lists in the background; the page shows a placeholder meanwhile.
    pub fn read_skills(&mut self, cx: &mut Context<Self>) {
        self.skills.skills = Load::Loading;
        self.skills.tools = Load::Loading;
        let skills = hub_skills::read_skills_args();
        self.fetch(skills, parse_skills, cx, |v, l| v.skills.skills = l);
        let tools = hub_skills::read_mcp_args(false);
        self.fetch(tools, parse_mcp, cx, |v, l| v.skills.tools = l);
        cx.notify();
    }

    /// Runs a read in the space's folder and hands what it parsed to `set`.
    fn fetch<T: Send + 'static>(
        &self,
        args: Vec<String>,
        parse: fn(&str) -> Result<T, String>,
        cx: &mut Context<Self>,
        set: fn(&mut HubView, Load<T>),
    ) {
        let job = match &self.folder {
            Some(folder) => Job::plain(args).cwd(folder),
            None => Job::plain(args),
        };
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move {
            let out = runner(&job);
            match out.ok() {
                true => parse(&out.stdout),
                false => Err(out.output().trim().to_string()),
            }
        });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                let load = match read {
                    Ok(value) => Load::Ready(value),
                    Err(why) => {
                        tracing::warn!("hub: skills not read: {why}");
                        Load::Failed(why)
                    }
                };
                set(view, load);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_skills_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.skills.tab = tab;
        cx.notify();
    }

    pub(super) fn skills_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let tab = self.skills.tab;
        let hint = match tab {
            Tab::Skills => "hub.skills.hint.skills",
            Tab::Tools => "hub.skills.hint.mcp",
        };
        let body = match tab {
            Tab::Skills => self.skills_tab(c, cx),
            Tab::Tools => self.tools_tab(c, cx),
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(tab_button("hub-skills-tab-skills", Tab::Skills, tab, c, cx))
                    .child(tab_button("hub-skills-tab-mcp", Tab::Tools, tab, c, cx))
                    .child(div().text_color(c.muted).child(t(hint))),
            )
            .children(self.skills_notice(c))
            .child(
                div()
                    .id("hub-skills-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            )
    }

    fn skills_tab(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let skills = match &self.skills.skills {
            Load::Loading => return placeholder(c),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-skills", Self::read_skills, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(s) if s.skills.is_empty() => return muted("hub.skills.empty"),
            Load::Ready(s) => s,
        };
        let locale = active_locale();
        let rows = skills
            .skills
            .iter()
            .map(|s| skill_row(s, c, cx))
            .collect::<Vec<_>>();
        let tokens = t_with(
            "hub.skills.total",
            &[("tokens", &thousands(locale, skills.total_tokens))],
        );
        div()
            .flex()
            .flex_col()
            .child(header(c))
            .children(rows)
            .child(summary(percent(locale, skills.total_tokens), tokens, c))
            .child(note(c))
    }

    fn tools_tab(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let tools = match &self.skills.tools {
            Load::Loading => return placeholder(c),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-mcp", Self::read_skills, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(s) if s.servers.is_empty() => return muted("hub.skills.empty_tools"),
            Load::Ready(s) => s,
        };
        let locale = active_locale();
        let known: u32 = tools
            .servers
            .iter()
            .filter(|t| t.enabled)
            .map(|t| match t.cost {
                Cost::Known { tokens, .. } => tokens,
                Cost::NoData { .. } => 0,
            })
            .sum();
        let unknown = match hub_skills::unmeasured(tools) {
            0 => t("hub.skills.unmeasured.none"),
            n => t_with("hub.skills.unmeasured", &[("count", &n.to_string())]),
        };
        let measured = t_with(
            "hub.skills.measured",
            &[("tokens", &thousands(locale, known))],
        );
        let rows = tools
            .servers
            .iter()
            .map(|s| tool_row(s, self.skills.probe == Probe::Done, c, cx))
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .child(self.probe_row(c, cx))
            .child(header(c))
            .children(rows)
            .child(summary(percent(locale, known), measured, c))
            .child(div().text_color(c.muted).child(unknown))
            .child(recommendations(tools, c, cx))
            .child(note(c))
    }
}

/// "Qué desactivar": the idle tools aval suggests, biggest saving first.
fn recommendations(tools: &Tools, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let locale = active_locale();
    let rows: Vec<_> = hub_skills::recommended(tools)
        .into_iter()
        .map(|tool| {
            let tokens = match tool.cost {
                Cost::Known { tokens, .. } => tokens,
                Cost::NoData { .. } => 0,
            };
            let saves = t_with("hub.skills.saves", &[("pct", &percent(locale, tokens))]);
            let target = Target::Tool(tool.name.clone());
            div()
                .id(SharedString::from(format!("hub-rec-{}", tool.name)))
                .role(Role::Button)
                .flex()
                .gap(px(12.))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_skill(target.clone(), cx)))
                .child(div().font_family(MONO).child(tool.name.clone()))
                .child(div().text_color(c.ok).child(saves))
        })
        .collect();
    let lede = match rows.is_empty() {
        true => "hub.skills.rec.none",
        false => "hub.skills.rec.lede",
    };
    div()
        .mt(px(12.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("hub.skills.rec.title")),
        )
        .child(div().text_color(c.muted).child(t(lede)))
        .children(rows)
}

fn tab_button(
    id: &'static str,
    tab: Tab,
    current: Tab,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let label = t(match tab {
        Tab::Skills => "hub.skills.tab.skills",
        Tab::Tools => "hub.skills.tab.mcp",
    });
    let on = tab == current;
    div()
        .id(id)
        .role(Role::Tab)
        .aria_label(SharedString::from(label.clone()))
        .h(px(32.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { c.fg } else { c.muted })
        .when(on, |d| d.bg(c.sel))
        .hover(|s| s.bg(c.hover))
        .on_click(cx.listener(move |this, _, _, cx| this.pick_skills_tab(tab, cx)))
        .child(label)
}

const SCOPE_W: f32 = 96.;
const STATE_W: f32 = 120.;
const SIZE_W: f32 = 140.;
const USES_W: f32 = 56.;
const SWITCH_W: f32 = 44.;

/// Nombre, Proyectos, Estado, Ocupa, Usos.
fn header(c: &'static Colors) -> Div {
    let cell = |key: &str, w: Option<f32>| {
        let d = div().child(t(key));
        match w {
            Some(w) => d.w(px(w)).flex_none(),
            None => d.flex_1().min_w_0(),
        }
    };
    div()
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(c.border)
        .text_size(px(11.))
        .text_color(c.muted)
        .child(cell("hub.skills.col.name", None))
        .child(cell("hub.skills.col.scope", Some(SCOPE_W)))
        .child(cell("hub.skills.col.state", Some(STATE_W)))
        .child(cell("hub.skills.col.size", Some(SIZE_W)))
        .child(cell("hub.skills.col.uses", Some(USES_W)))
        .child(div().w(px(SWITCH_W)).flex_none())
}

/// What one row shows, apart from its colours.
struct Row {
    name: String,
    sub: String,
    scope: &'static str,
    /// The copy key of the state, and whether it is drawn as an outline.
    state: (&'static str, bool),
    /// The share of the room and the line under it.
    size: (String, String),
    uses: u32,
    dim: bool,
    /// The switch; none for a row that is read-only text (`name-only`).
    switch: Option<Stateful<Div>>,
}

fn row(r: Row, c: &'static Colors) -> Div {
    let fg = if r.dim { c.muted } else { c.fg };
    let (state, outlined) = r.state;
    div()
        .min_h(px(44.))
        .py(px(4.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().font_family(MONO).text_color(fg).child(r.name))
                .child(div().text_size(px(11.)).text_color(c.muted).child(r.sub)),
        )
        .child(div().w(px(SCOPE_W)).flex_none().child(t(r.scope)))
        .child(
            div().w(px(STATE_W)).flex_none().flex().child(
                div()
                    .h(px(20.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(10.))
                    .text_size(px(11.))
                    .text_color(if outlined { c.muted } else { c.fg })
                    .when(outlined, |d| d.border_1().border_color(c.border))
                    .when(!outlined, |d| d.bg(c.sel))
                    .child(t(state)),
            ),
        )
        .child(
            div()
                .w(px(SIZE_W))
                .flex_none()
                .flex()
                .flex_col()
                .child(div().text_color(fg).child(r.size.0))
                .child(div().text_size(px(11.)).text_color(c.muted).child(r.size.1)),
        )
        .child(
            div()
                .w(px(USES_W))
                .flex_none()
                .text_color(if r.uses > 0 { c.fg } else { c.muted })
                .child(thousands(active_locale(), r.uses)),
        )
        .child(div().w(px(SWITCH_W)).flex_none().flex().children(r.switch))
}

/// The switch of a row: on draws the knob to the right; a connector is locked.
fn switch(
    target: Target,
    on: bool,
    locked: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let verb = t(if on {
        "hub.skills.off"
    } else {
        "hub.skills.on"
    });
    let label = format!("{verb} {}", target.name());
    let knob = div()
        .size(px(14.))
        .rounded_full()
        .bg(if on { c.panel } else { c.strong });
    let track = div()
        .id(SharedString::from(format!("hub-switch-{}", target.name())))
        .role(Role::Switch)
        .aria_label(SharedString::from(label))
        .w(px(32.))
        .h(px(18.))
        .px(px(2.))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .rounded_full()
        .bg(if on { c.fg } else { c.sel })
        .child(knob);
    if locked {
        return track.opacity(0.5).cursor_not_allowed();
    }
    track
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_skill(target.clone(), cx)))
}

fn skill_row(s: &Skill, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let locale = active_locale();
    let state = match s.state {
        SkillState::On => ("hub.skills.state.on", false),
        SkillState::NameOnly => ("hub.skills.state.name_only", false),
        SkillState::Off => ("hub.skills.state.off", true),
    };
    let tokens = t_with(
        "hub.skills.tokens",
        &[("count", &thousands(locale, s.tokens))],
    );
    row(
        Row {
            name: s.name.clone(),
            sub: s.path.clone(),
            scope: match s.scope {
                SkillScope::Project => "hub.skills.scope.here",
                _ => "hub.skills.scope.all",
            },
            state,
            size: (percent(locale, s.tokens), tokens),
            uses: s.calls,
            dim: s.state == SkillState::Off,
            // A skill that loads only its name is shown as text, not as a switch.
            switch: (s.state != SkillState::NameOnly).then(|| {
                let on = s.state == SkillState::On;
                switch(Target::Skill(s.name.clone()), on, false, c, cx)
            }),
        },
        c,
    )
}

fn tool_row(s: &Tool, probed: bool, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let size = match &s.cost {
        Cost::Known { tokens, tools } => (
            percent(active_locale(), *tokens),
            counted("hub.skills.tool_count", *tools as usize),
        ),
        // aval cannot measure a claude.ai connector, whatever the probe does.
        Cost::NoData { .. } if probed && s.scope == ToolScope::Connector => (
            t("hub.skills.unmeasured.cell"),
            t("hub.skills.unmeasurable"),
        ),
        // The reason when a probe said one; else the way to measure it.
        Cost::NoData { reason } => (
            t("hub.skills.unmeasured.cell"),
            reason.clone().unwrap_or_else(|| t("hub.skills.probe")),
        ),
    };
    row(
        Row {
            name: s.name.clone(),
            sub: t(match s.transport.as_str() {
                "stdio" => "hub.skills.runs.local",
                "http" => "hub.skills.runs.web",
                _ => "hub.skills.runs.claude",
            }),
            scope: match s.scope {
                ToolScope::Local | ToolScope::Project => "hub.skills.scope.here",
                _ => "hub.skills.scope.all",
            },
            state: match s.enabled {
                true => ("hub.skills.state.on", false),
                false => ("hub.skills.state.off", true),
            },
            size,
            uses: s.calls,
            dim: !s.enabled,
            switch: Some(switch(
                Target::Tool(s.name.clone()),
                s.enabled,
                s.scope == ToolScope::Connector,
                c,
                cx,
            )),
        },
        c,
    )
}

/// "En total ocupan, en cada conversación" with the share and the tokens.
fn summary(share: String, tokens: String, c: &'static Colors) -> Div {
    div()
        .mt(px(12.))
        .flex()
        .items_baseline()
        .gap(px(8.))
        .child(div().text_color(c.muted).child(t("hub.skills.total.title")))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(share))
        .child(div().text_color(c.muted).child(tokens))
}

/// "Lo que ocupa es una estimación. Los usos cuentan los últimos 30 días."
fn note(c: &'static Colors) -> Div {
    div()
        .mt(px(8.))
        .text_size(px(11.))
        .text_color(c.muted)
        .child(t("hub.skills.note"))
}
