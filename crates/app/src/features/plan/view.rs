//! The plan view (Plan board): a read-only list of the tasks of an `odd/tasks`
//! file, the runs on them and the branch's last commits. It has no tick
//! control and no write path: the plan changes in its file.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::plan::{Model, RunState, Status};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, Context, Div, EventEmitter, FontWeight, IntoElement, Render, Role, SharedString,
    Window, div, prelude::*, px,
};

use super::load::{Loaded, Shown};
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The board's plan panel width.
pub const WIDTH: f32 = 540.;
const ROW: f32 = 52.;
/// The board lists the last three commits.
const COMMITS: usize = 3;

/// What the view asks of its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanEvent {
    /// The person chose another plan file of the list.
    Pick(usize),
}

impl EventEmitter<PlanEvent> for PlanView {}

pub struct PlanView {
    pub loaded: Loaded,
    pub theme: Theme,
}

fn mono(text: impl Into<SharedString>) -> Div {
    div().font_family("JetBrains Mono").child(text.into())
}

fn state_label(state: RunState) -> Option<String> {
    let key = match state {
        RunState::Running => "plan.running",
        RunState::Waiting => "plan.waiting",
        RunState::Blocked => "plan.blocked",
        RunState::Preparing => "plan.preparing",
        RunState::Done | RunState::Stopped => return None,
    };
    Some(t(key))
}

impl PlanView {
    fn file(&self) -> String {
        let at = self.loaded.picked.unwrap_or(0);
        self.loaded.files.get(at).cloned().unwrap_or_default()
    }

    fn row(&self, model: &Model, i: usize, c: &'static Colors) -> impl IntoElement {
        let row = &model.rows[i];
        let (glyph, glyph_color, title_color, bg) = match row.status {
            Status::Done => ("√", c.ok, c.fg, None),
            Status::Run(_) => ("›", c.fg, c.fg, Some(c.raised)),
            Status::Todo => ("·", c.muted, c.muted, None),
        };
        let meta = match row.status {
            Status::Run(state) => state_label(state),
            _ => None,
        }
        .or_else(|| row.item.detail.first().cloned())
        .unwrap_or_default();
        div()
            .id(("task", i))
            .role(Role::ListItem)
            .h(px(ROW))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(c.border)
            .when_some(bg, |d, bg| d.bg(bg))
            .child(mono(glyph).w(px(14.)).text_color(glyph_color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(title_color)
                            .truncate()
                            .child(row.item.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(c.muted)
                            .truncate()
                            .child(meta),
                    ),
            )
            .when_some(row.tests, |d, tests| {
                d.child(
                    mono(t_with(
                        "run.tests.packages",
                        &[
                            ("passed", &tests.passed.to_string()),
                            ("total", &tests.total.to_string()),
                        ],
                    ))
                    .text_color(c.muted),
                )
            })
            .child(mono(model.hash(row).unwrap_or_default().to_string()).text_color(c.muted))
    }

    fn body(&self, c: &'static Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let message = |key: &str| {
            vec![
                div()
                    .mt(px(16.))
                    .text_color(c.muted)
                    .child(t(key))
                    .into_any_element(),
            ]
        };
        let model = match &self.loaded.shown {
            Shown::Plan(model) => model,
            Shown::Empty => return message("plan.empty"),
            Shown::Unreadable => return message("plan.unreadable"),
            Shown::None => return message("plan.none"),
        };
        let bars = model.rows.iter().map(|r| {
            let color = match r.status {
                Status::Done => c.fg,
                Status::Run(_) => c.muted,
                Status::Todo => c.border,
            };
            div().flex_1().h(px(4.)).rounded(px(2.)).bg(color)
        });
        let rows = (0..model.rows.len()).map(|i| self.row(model, i, c));
        let commits: Vec<_> = model.log.iter().take(COMMITS).collect();
        vec![
            div()
                .mt(px(12.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(model.title.clone()),
                )
                .child(div().text_color(c.muted).child(model.summary()))
                .into_any_element(),
            div()
                .mt(px(12.))
                .h(px(4.))
                .flex()
                .gap(px(4.))
                .children(bars)
                .into_any_element(),
            div()
                .id("plan-list")
                .role(Role::List)
                .mt(px(16.))
                .border_t_1()
                .border_color(c.border)
                .children(rows)
                .into_any_element(),
            div().flex_1().into_any_element(),
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_color(c.muted)
                        .font_weight(FontWeight::MEDIUM)
                        .child(t_with("plan.commits", &[("branch", &model.branch)])),
                )
                .children(match commits.is_empty() {
                    true => vec![div().text_color(c.muted).child(t("plan.commits.none"))],
                    false => commits
                        .iter()
                        .map(|cm| {
                            div()
                                .h(px(22.))
                                .flex()
                                .gap(px(10.))
                                .child(mono(cm.hash.clone()).text_color(c.muted))
                                .child(div().truncate().child(cm.subject.clone()))
                        })
                        .collect(),
                })
                .into_any_element(),
            self.others(c, cx),
        ]
    }

    /// The other plan files, to switch to one.
    fn others(&self, c: &'static Colors, cx: &mut Context<Self>) -> AnyElement {
        let picked = self.loaded.picked;
        let rest = self
            .loaded
            .files
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != picked);
        div()
            .mt(px(8.))
            .flex()
            .gap(px(8.))
            .children(rest.map(|(i, name)| {
                div()
                    .id(("plan-file", i))
                    .role(Role::Button)
                    .px(px(8.))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
                    .text_color(c.muted)
                    .child(name.clone())
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(PlanEvent::Pick(i))))
            }))
            .into_any_element()
    }
}

impl Render for PlanView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let file = self.file();
        div()
            .id("plan")
            .role(Role::Region)
            .aria_label(SharedString::from(t_with("plan.title", &[("file", &file)])))
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .px(px(20.))
            .py(px(16.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.strong)
            .bg(c.panel)
            .text_size(px(12.))
            .text_color(c.fg)
            .child(
                mono(t_with("plan.title", &[("file", &file)]))
                    .h(px(20.))
                    .text_size(px(11.))
                    .text_color(c.muted),
            )
            .child(div().text_color(c.muted).child(t("plan.live")))
            .children(self.body(c, cx))
            .child(
                div()
                    .mt(px(12.))
                    .text_color(c.muted)
                    .child(t("plan.footer")),
            )
    }
}
