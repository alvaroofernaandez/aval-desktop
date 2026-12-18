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
use crate::assets::Icon;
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
        let (table, side) = match tab {
            Tab::Skills => self.skills_tab(c, cx),
            Tab::Tools => self.tools_tab(c, cx),
        };
        // The line a switch or a probe leaves replaces the hint until the page is opened again.
        let status = self
            .skills_notice(c)
            .unwrap_or_else(|| div().text_color(c.muted).child(t(hint)));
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
                    .child(tab_button("hub-skills-tab-mcp", Tab::Tools, tab, c, cx)),
            )
            .child(
                div()
                    .h(px(32.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(status))
                    .children((tab == Tab::Tools).then(|| self.probe_button(c, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(12.))
                    .child(
                        div()
                            .id("hub-skills-body")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .child(table),
                    )
                    .children(side),
            )
    }

    /// The table column and, once the list is read, the cards beside it.
    fn skills_tab(&self, c: &'static Colors, cx: &mut Context<Self>) -> (Div, Option<Div>) {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let skills = match &self.skills.skills {
            Load::Loading => return (placeholder(c), None),
            Load::Failed(why) => {
                let retry = self.read_failed(why, "hub-retry-skills", Self::read_skills, c, cx);
                return (retry, None);
            }
            Load::Unsupported => return (muted("hub.needs_newer"), None),
            Load::Ready(s) if s.skills.is_empty() => return (muted("hub.skills.empty"), None),
            Load::Ready(s) => s,
        };
        let locale = active_locale();
        let widest = skills.skills.iter().map(|s| s.tokens).max().unwrap_or(0);
        let rows = skills
            .skills
            .iter()
            .map(|s| skill_row(s, widest, c, cx))
            .collect::<Vec<_>>();
        let footer = div()
            .h(px(36.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(c.border)
            .bg(c.panel)
            .child(
                div()
                    .flex_1()
                    .text_color(c.muted)
                    .child(t("hub.skills.total.title")),
            )
            .child(
                div()
                    .font_family(MONO)
                    .child(percent(locale, skills.total_tokens)),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(t_with(
                        "hub.skills.total",
                        &[("tokens", &thousands(locale, skills.total_tokens))],
                    )),
            );
        let loads = skills
            .skills
            .iter()
            .filter(|s| s.state != SkillState::Off)
            .count();
        let total = skills.skills.len();
        let counts = match total - loads {
            0 => t_with("hub.skills.counts.all", &[("total", &total.to_string())]),
            n => t_with(
                if n == 1 {
                    "hub.skills.counts"
                } else {
                    "hub.skills.counts.many"
                },
                &[("loads", &loads.to_string()), ("total", &total.to_string())],
            ),
        };
        let table = div()
            .flex()
            .flex_col()
            .child(table_frame(
                Cols::SKILLS,
                "hub.skills.col.state",
                rows,
                Some(footer),
                c,
            ))
            .child(note("hub.skills.note.skills", c));
        let side = side_column()
            .child(stat_card(
                percent(locale, skills.total_tokens),
                counts,
                t_with(
                    "hub.skills.tokens",
                    &[("count", &thousands(locale, skills.total_tokens))],
                ),
                c,
            ))
            .child(
                info_card(
                    "hub.skills.switch.title",
                    &[
                        (
                            Icon::FileText,
                            "hub.skills.switch.writes",
                            Some("~/.claude/settings.json"),
                        ),
                        (Icon::Lock, "hub.skills.switch.backup", None),
                        (Icon::Undo2, "hub.skills.switch.undo", None),
                    ],
                    c,
                )
                .h(px(184.))
                .flex_none(),
            )
            .child(
                info_card(
                    "hub.skills.how.title",
                    &[
                        (Icon::Gauge, "hub.skills.how.size", None),
                        (Icon::Clock, "hub.skills.how.uses", None),
                        (Icon::Info, "hub.skills.how.files", None),
                    ],
                    c,
                )
                .flex_1(),
            );
        (table, Some(side))
    }

    fn tools_tab(&self, c: &'static Colors, cx: &mut Context<Self>) -> (Div, Option<Div>) {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let tools = match &self.skills.tools {
            Load::Loading => return (placeholder(c), None),
            Load::Failed(why) => {
                let retry = self.read_failed(why, "hub-retry-mcp", Self::read_skills, c, cx);
                return (retry, None);
            }
            Load::Unsupported => return (muted("hub.needs_newer"), None),
            Load::Ready(s) if s.servers.is_empty() => {
                return (muted("hub.skills.empty_tools"), None);
            }
            Load::Ready(s) => s,
        };
        let locale = active_locale();
        let probed = self.skills.probe == Probe::Done;
        let known: u32 = tools
            .servers
            .iter()
            .filter(|t| t.enabled)
            .map(|t| match t.cost {
                Cost::Known { tokens, .. } => tokens,
                Cost::NoData { .. } => 0,
            })
            .sum();
        let unknown = match (hub_skills::unmeasured(tools), probed) {
            (0, _) => t("hub.skills.unmeasured.none"),
            (n, false) => t_with("hub.skills.unmeasured", &[("count", &n.to_string())]),
            (n, true) => t_with(
                "hub.skills.unmeasured.connector",
                &[("count", &n.to_string())],
            ),
        };
        let measured = t_with(
            "hub.skills.measured",
            &[("tokens", &thousands(locale, known))],
        );
        let rows = tools
            .servers
            .iter()
            .map(|s| tool_row(s, probed, c, cx))
            .collect::<Vec<_>>();
        let table = div()
            .flex()
            .flex_col()
            .child(table_frame(
                Cols::TOOLS,
                "hub.skills.col.runs",
                rows,
                None,
                c,
            ))
            .child(note("hub.skills.note", c));
        let side = side_column()
            .child(stat_card(percent(locale, known), unknown, measured, c))
            .child(
                recommendations(tools, probed, c, cx)
                    .h(px(200.))
                    .flex_none(),
            )
            .child(
                info_card(
                    "hub.skills.probe",
                    &[
                        (Icon::Clock, "hub.skills.probe_running", None),
                        (Icon::FileText, "hub.skills.probe.saves", None),
                        (Icon::Lock, "hub.skills.probe.secrets", None),
                    ],
                    c,
                )
                .flex_1(),
            );
        (table, Some(side))
    }
}

fn side_column() -> Div {
    div().w(px(284.)).flex_none().flex().flex_col().gap(px(8.))
}

/// A card of the side column: title, then what `body` adds.
fn card(title: &str, c: &'static Colors) -> Div {
    div()
        .px(px(16.))
        .py(px(12.))
        .min_h_0()
        .overflow_hidden()
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(
            div()
                .h(px(22.))
                .flex()
                .items_center()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t(title)),
        )
}

/// "Lo que ocupan": the share big, a line under it and the tokens.
fn stat_card(share: String, line: String, tokens: String, c: &'static Colors) -> Div {
    card("hub.skills.card.total", c)
        .h(px(122.))
        .flex_none()
        .child(
            div()
                .mt(px(6.))
                .flex()
                .items_baseline()
                .gap(px(6.))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(24.))
                        .line_height(px(32.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(share),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(c.muted)
                        .child(t("hub.skills.card.per_chat")),
                ),
        )
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(c.muted)
                .child(line),
        )
        .child(
            div()
                .font_family(MONO)
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(c.muted)
                .child(tokens),
        )
}

/// A card of icon-and-sentence lines; a line may carry a mono detail under it.
fn info_card(title: &str, lines: &[(Icon, &str, Option<&str>)], c: &'static Colors) -> Div {
    let lines = lines.iter().map(|(icon, key, detail)| {
        div()
            .flex()
            .gap(px(8.))
            .items_start()
            .text_size(px(12.))
            .line_height(px(17.))
            .child(div().pt(px(1.)).child(icon.view(13.).text_color(c.muted)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(t(key))
                    .children(detail.map(|d| {
                        div()
                            .font_family(MONO)
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(c.muted)
                            .child(d.to_string())
                    })),
            )
    });
    card(title, c).child(
        div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(lines),
    )
}

/// "Qué desactivar": the idle tools aval suggests, biggest saving first.
fn recommendations(
    tools: &Tools,
    probed: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Div {
    let locale = active_locale();
    let rows: Vec<_> =
        hub_skills::recommended(tools)
            .into_iter()
            .map(|tool| {
                let tokens = match tool.cost {
                    Cost::Known { tokens, .. } => tokens,
                    Cost::NoData { .. } => 0,
                };
                let saves = t_with("hub.skills.saves", &[("pct", &percent(locale, tokens))]);
                let target = Target::Tool(tool.name.clone());
                let label = t_with("hub.skills.review.label", &[("name", &tool.name)]);
                div()
                    .h(px(48.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(c.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(px(12.))
                                    .child(tool.name.clone()),
                            )
                            .child(div().text_size(px(11.)).text_color(c.ok).child(saves)),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("hub-rec-{}", tool.name)))
                            .role(Role::Button)
                            .aria_label(SharedString::from(label))
                            .h(px(26.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(c.border)
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .hover(|s| s.bg(c.hover))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_skill(target.clone(), cx)
                            }))
                            .child(t("hub.skills.review")),
                    )
            })
            .collect();
    let empty = rows.is_empty();
    let rest = match probed {
        true => "hub.skills.rec.rest",
        false => "hub.skills.rec.measure",
    };
    card("hub.skills.rec.title", c)
        .child(
            div()
                .my(px(6.))
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(c.muted)
                .child(t("hub.skills.rec.lede")),
        )
        .children(rows)
        .children(empty.then(|| {
            div()
                .text_size(px(12.))
                .line_height(px(17.))
                .child(t("hub.skills.rec.none"))
                .child(div().mt(px(6.)).text_color(c.muted).child(t(rest)))
        }))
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

/// Column widths of one table; `gap` is the extra room before the switch.
#[derive(Clone, Copy)]
struct Cols {
    scope: f32,
    mid: f32,
    size: f32,
    uses: f32,
    gap: f32,
}

impl Cols {
    const SKILLS: Cols = Cols {
        scope: 92.,
        mid: 84.,
        size: 56.,
        uses: 48.,
        gap: 8.,
    };
    const TOOLS: Cols = Cols {
        scope: 92.,
        mid: 84.,
        size: 112.,
        uses: 44.,
        gap: 4.,
    };
}

const SWITCH_W: f32 = 32.;

/// The table inside its frame: header, the rows, an optional footer.
fn table_frame(
    cols: Cols,
    mid_key: &str,
    rows: Vec<Div>,
    footer: Option<Div>,
    c: &'static Colors,
) -> Div {
    div()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(header(cols, mid_key, c))
        .children(rows)
        .children(footer)
}

/// Nombre, Proyectos, Estado (or Se ejecuta), Ocupa, Usos.
fn header(cols: Cols, mid_key: &str, c: &'static Colors) -> Div {
    let cell = |key: &str, w: f32| div().w(px(w)).flex_none().child(t(key));
    div()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(11.))
        .text_color(c.muted)
        .child(div().flex_1().min_w_0().child(t("hub.skills.col.name")))
        .child(cell("hub.skills.col.scope", cols.scope))
        .child(cell(mid_key, cols.mid))
        .child(cell("hub.skills.col.size", cols.size))
        .child(cell("hub.skills.col.uses", cols.uses).flex().justify_end())
        .child(div().w(px(cols.gap + SWITCH_W)).flex_none())
}

/// The cell between the scope and the size.
enum Mid {
    /// A skill's state: the copy key and whether it is drawn as an outline.
    Pill(&'static str, bool),
    /// Where a tool runs.
    Text(String),
}

/// What "Ocupa" shows.
enum Size {
    /// A skill: a bar of `px` out of 48 and what it says for a screen reader.
    Bar(f32, String),
    /// A tool: the share and the line under it.
    Cost(String, String),
}

/// What one row shows, apart from its colours.
struct Row {
    name: String,
    /// The line under the name; none for a tool.
    sub: Option<String>,
    scope: &'static str,
    mid: Mid,
    size: Size,
    uses: u32,
    dim: bool,
    /// The switch; none for a row that is read-only text (`name-only`).
    switch: Option<Stateful<Div>>,
}

fn row(r: Row, cols: Cols, c: &'static Colors) -> Div {
    let fg = if r.dim { c.muted } else { c.fg };
    let mid = match r.mid {
        Mid::Pill(key, outlined) => div()
            .h(px(18.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(9.))
            .text_size(px(11.))
            .text_color(if outlined { c.muted } else { c.fg })
            .when(outlined, |d| d.border_1().border_color(c.border))
            .when(!outlined, |d| d.bg(c.sel))
            .child(t(key)),
        Mid::Text(text) => div().text_color(c.muted).child(text),
    };
    let size = match r.size {
        Size::Bar(width, label) => div()
            .id(SharedString::from(format!("hub-bar-{}", r.name)))
            .role(Role::Group)
            .aria_label(SharedString::from(label))
            .w(px(48.))
            .h(px(6.))
            .flex()
            .overflow_hidden()
            .rounded(px(3.))
            .bg(c.sel)
            .child(div().w(px(width)).bg(fg))
            .into_any_element(),
        Size::Cost(main, sub) => div()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .font_family(MONO)
                    .line_height(px(16.))
                    .text_color(fg)
                    .child(main),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(c.muted)
                    .child(sub),
            )
            .into_any_element(),
    };
    div()
        .min_h(px(40.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .border_t_1()
        .border_color(c.border)
        .text_size(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_family(MONO)
                        .line_height(px(16.))
                        .text_color(fg)
                        .child(r.name.clone()),
                )
                .children(r.sub.map(|sub| {
                    div()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(c.muted)
                        .child(sub)
                })),
        )
        .child(
            div()
                .w(px(cols.scope))
                .flex_none()
                .text_color(c.muted)
                .child(t(r.scope)),
        )
        .child(div().w(px(cols.mid)).flex_none().flex().child(mid))
        .child(div().w(px(cols.size)).flex_none().flex().child(size))
        .child(
            div()
                .w(px(cols.uses))
                .flex_none()
                .flex()
                .justify_end()
                .font_family(MONO)
                .text_color(if r.uses > 0 { c.fg } else { c.muted })
                .child(thousands(active_locale(), r.uses)),
        )
        .child(
            div()
                .w(px(cols.gap + SWITCH_W))
                .flex_none()
                .flex()
                .justify_end()
                .children(r.switch),
        )
}

/// The switch of a row: on draws the knob to the right; a connector is a lock.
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
    let id = SharedString::from(format!("hub-switch-{}", target.name()));
    if locked {
        return div()
            .id(id)
            .role(Role::Switch)
            .aria_label(SharedString::from(label))
            .w(px(SWITCH_W))
            .h(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(c.border)
            .cursor_not_allowed()
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_skill(target.clone(), cx)))
            .child(Icon::Lock.view(12.).text_color(c.muted));
    }
    let knob = div()
        .size(px(12.))
        .rounded_full()
        .bg(if on { c.panel } else { c.strong });
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(SharedString::from(label))
        .w(px(SWITCH_W))
        .h(px(18.))
        .px(px(3.))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .rounded_full()
        .bg(if on { c.fg } else { c.sel })
        .child(knob)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_skill(target.clone(), cx)))
}

fn skill_row(s: &Skill, widest: u32, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let locale = active_locale();
    let state = match s.state {
        SkillState::On => ("hub.skills.state.on", false),
        SkillState::NameOnly => ("hub.skills.state.name_only", false),
        SkillState::Off => ("hub.skills.state.off", true),
    };
    let width = match widest {
        0 => 0.,
        w => (s.tokens as f32 / w as f32 * 48.).round(),
    };
    let label = t_with(
        "hub.skills.size_label",
        &[("count", &thousands(locale, s.tokens))],
    );
    row(
        Row {
            name: s.name.clone(),
            sub: Some(s.path.clone()),
            scope: match s.scope {
                SkillScope::Project => "hub.skills.scope.here",
                _ => "hub.skills.scope.all",
            },
            mid: Mid::Pill(state.0, state.1),
            size: Size::Bar(width, label),
            uses: s.calls,
            dim: s.state == SkillState::Off,
            // A skill that loads only its name is shown as text, not as a switch.
            switch: (s.state != SkillState::NameOnly).then(|| {
                let on = s.state == SkillState::On;
                switch(Target::Skill(s.name.clone()), on, false, c, cx)
            }),
        },
        Cols::SKILLS,
        c,
    )
}

fn tool_row(s: &Tool, probed: bool, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let size = match &s.cost {
        Cost::Known { tokens, tools } => Size::Cost(
            percent(active_locale(), *tokens),
            counted("hub.skills.tool_count", *tools as usize),
        ),
        // aval cannot measure a claude.ai connector, whatever the probe does.
        Cost::NoData { .. } if probed && s.scope == ToolScope::Connector => Size::Cost(
            t("hub.skills.unmeasured.cell"),
            t("hub.skills.unmeasurable"),
        ),
        // The reason when a probe said one; else the way to measure it.
        Cost::NoData { reason } => Size::Cost(
            t("hub.skills.unmeasured.cell"),
            reason.clone().unwrap_or_else(|| t("hub.skills.probe")),
        ),
    };
    row(
        Row {
            name: s.name.clone(),
            sub: None,
            scope: match s.scope {
                ToolScope::Local | ToolScope::Project => "hub.skills.scope.here",
                _ => "hub.skills.scope.all",
            },
            mid: Mid::Text(t(match s.transport.as_str() {
                "stdio" => "hub.skills.runs.local",
                "http" => "hub.skills.runs.web",
                _ => "hub.skills.runs.claude",
            })),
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
        Cols::TOOLS,
        c,
    )
}

/// The line under the table, e.g. "Los usos cuentan los últimos 30 días."
fn note(key: &str, c: &'static Colors) -> Div {
    div()
        .mt(px(10.))
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(c.muted)
        .child(t(key))
}
