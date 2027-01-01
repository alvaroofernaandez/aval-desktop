//! The Review view: the diff panel and the aside (Review board). It draws a
//! `Session`; keys and clicks call the session, which asks core.

use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::review::{
    Block, Comment, File, Gate, Kind, Mark, Row, Status, block_at, block_of, count_label,
    delta_label, send_label, totals,
};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight,
    HighlightStyle, IntoElement, KeyDownEvent, Render, Role, ScrollEvent, SharedString, Stateful,
    StyledText, Window, div, prelude::*, px,
};

use super::layout::{self, height, scroll_into_view, window};
use super::session::{ReviewCore, Session};
use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The board's diff panel and aside widths, and the gap between them.
pub const DIFF_WIDTH: f32 = 676.;
pub const ASIDE_WIDTH: f32 = 320.;
const GAP: f32 = 6.;
const GUTTER: f32 = 40.;
const MARK: f32 = 16.;
/// The comment card and box start under the gutters and the marker.
const INDENT: f32 = 96.;
/// The diff body of the board's 772 px panel: less header, footer and padding.
const BODY: f32 = 682.;

/// What the view asks of its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewEvent {
    /// Esc with no comment box open.
    Close,
}

impl<C: ReviewCore + 'static> EventEmitter<ReviewEvent> for ReviewView<C> {}

pub struct ReviewView<C: ReviewCore + 'static> {
    session: Session<C>,
    theme: Theme,
    scroll: f32,
    body: f32,
    focus: FocusHandle,
}

impl<C: ReviewCore + 'static> Focusable for ReviewView<C> {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl<C: ReviewCore + 'static> ReviewView<C> {
    pub fn new(session: Session<C>, theme: Theme, cx: &mut Context<Self>) -> Self {
        ReviewView {
            session,
            theme,
            scroll: 0.,
            body: BODY,
            focus: cx.focus_handle(),
        }
    }

    pub fn session(&self) -> &Session<C> {
        &self.session
    }

    /// For the owner's timer and watch: they call the session and repaint.
    pub fn session_mut(&mut self) -> &mut Session<C> {
        &mut self.session
    }

    /// The height of the diff body, when the panel is not the board's 772 px.
    pub fn set_body(&mut self, px: f32) {
        self.body = px;
    }

    fn heights(&self) -> Vec<f32> {
        let s = &self.session;
        s.rows()
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let editor = s.editor().is_some() && i == s.cursor();
                height(r.kind, s.comment_at(i).is_some(), editor)
            })
            .collect()
    }

    /// Keeps the line in view after the session moved it.
    fn follow(&mut self) {
        let heights = self.heights();
        self.scroll = scroll_into_view(&heights, self.session.cursor(), self.scroll, self.body);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let command = ks.modifiers.platform;
        if self.session.editor().is_some() {
            match ks.key.as_str() {
                "escape" => self.session.cancel(),
                "enter" if command => self.session.send(),
                "enter" => self.session.save(),
                "backspace" => self.session.backspace(),
                _ => match ks.key_char.as_deref() {
                    Some(c) if !command && !c.chars().any(char::is_control) => {
                        self.session.type_text(c);
                    }
                    _ => return,
                },
            }
        } else {
            match ks.key.as_str() {
                "j" | "down" => self.session.down(),
                "k" | "up" => self.session.up(),
                "a" => self.session.accept(),
                "r" => self.session.reject(),
                "c" | "enter" if !command => self.session.comment(),
                "enter" => self.session.send(),
                "]" => self.session.next_block(),
                "[" => self.session.prev_block(),
                "escape" => {
                    cx.emit(ReviewEvent::Close);
                    return;
                }
                _ => return,
            }
        }
        self.follow();
        cx.notify();
    }

    fn on_wheel(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        let total: f32 = self.heights().iter().sum();
        let max = (total - self.body).max(0.);
        let dy: f32 = ev.delta.pixel_delta(px(20.)).y.into();
        self.scroll = (self.scroll - dy).clamp(0., max);
        cx.notify();
    }
}

impl<C: ReviewCore + 'static> Render for ReviewView<C> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let diff = self.diff_panel(c, cx);
        let aside = self.aside(c, cx);
        div()
            .id("review")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .size_full()
            .flex()
            .gap(px(GAP))
            .font_family("Inter")
            .text_color(c.fg)
            .child(diff)
            .child(aside)
    }
}

fn cap(text: impl Into<String>, c: &Colors) -> Div {
    div()
        .h(px(18.))
        .px(px(5.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .text_color(c.fg)
        .font_family("JetBrains Mono")
        .text_size(px(11.))
        .line_height(px(16.))
        .child(text.into())
}

fn mono(text: impl Into<SharedString>) -> Div {
    div().font_family("JetBrains Mono").child(text.into())
}

fn icon(i: Icon, size: f32) -> crate::assets::IconView {
    i.view(size)
}

fn mark_label(m: Mark, c: &Colors) -> Option<Div> {
    let (glyph, color, key) = match m {
        Mark::Accepted => ("√", c.ok, "review.mark.accepted"),
        Mark::Rejected => ("×", c.fail, "review.mark.rejected"),
        Mark::Pending => return None,
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                mono(glyph)
                    .text_color(color)
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(t(key)),
    )
}

fn state_key(s: AgentState) -> &'static str {
    match s {
        AgentState::Working => "review.agent.working",
        AgentState::Blocked => "review.agent.blocked",
        AgentState::Idle => "review.agent.idle",
        AgentState::Done => "review.agent.done",
        AgentState::Error => "review.agent.error",
    }
}

fn hint(keys: &[&str], label: String, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .children(keys.iter().map(|k| cap(*k, c)))
        .child(label)
}

/// The path split into its folder and its name.
fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').map_or(("", path), |(_, name)| {
        (&path[..path.len() - name.len()], name)
    })
}

fn status_letter(file: &File) -> &'static str {
    if file.untracked {
        return "?";
    }
    match file.status {
        Status::Modified => "M",
        Status::Added => "A",
        Status::Deleted => "D",
        Status::Renamed => "R",
    }
}

impl<C: ReviewCore + 'static> ReviewView<C> {
    fn diff_panel(&self, c: &'static Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let s = &self.session;
        let file = s.selected();
        let path = file.map_or("", |f| f.path.as_str());
        let at = block_at(s.blocks(), s.cursor());
        let head = div()
            .h(px(40.))
            .flex_none()
            .px(px(8.))
            .pl(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(c.border)
            .text_size(px(12.))
            .child(icon(Icon::FilePlus, 14.).text_color(c.muted))
            .child(mono(path.to_string()).text_size(px(12.)))
            .children(file.map(|f| {
                mono(delta_label(f.add, f.del))
                    .text_size(px(11.))
                    .text_color(c.muted)
            }))
            .child(div().flex_1())
            .children(at.map(|i| {
                div()
                    .text_color(c.muted)
                    .child(block_of(i + 1, s.blocks().len()))
            }))
            .child(
                nav(Icon::ChevronUp, "review.block.prev", c)
                    .id("block-prev")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.prev_block();
                        this.follow();
                        cx.notify();
                    })),
            )
            .child(
                nav(Icon::ChevronDown, "review.block.next", c)
                    .id("block-next")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.next_block();
                        this.follow();
                        cx.notify();
                    })),
            );

        let heights = self.heights();
        let w = window(&heights, self.scroll, self.body);
        let rows: Vec<AnyElement> = (w.first..w.end).flat_map(|i| self.line(i, at, c)).collect();
        let body = div()
            .id("diff-body")
            .on_scroll(cx.listener(|this, ev, _, cx| this.on_wheel(ev, cx)))
            .flex_1()
            .min_h_0()
            .py(px(6.))
            .overflow_hidden()
            .font_family("JetBrains Mono")
            .text_size(px(12.))
            .line_height(px(20.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mt(px(w.before - self.scroll))
                    .children(rows),
            );

        let foot = div()
            .h(px(36.))
            .flex_none()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(14.))
            .border_t_1()
            .border_color(c.border)
            .text_size(px(12.))
            .text_color(c.muted)
            .child(hint(&["j", "k"], t("review.hint.move"), c))
            .child(hint(&["a"], t("review.hint.accept"), c))
            .child(hint(&["r"], t("review.hint.reject"), c))
            .child(hint(&["c"], t("review.hint.comment"), c))
            .child(hint(&["⌘↵"], t("review.hint.send"), c))
            .child(div().flex_1())
            .child(count_label(s.comments().len()));

        div()
            .id("review-diff")
            .role(Role::Region)
            .aria_label(SharedString::from(t_with(
                "review.diff.label",
                &[("path", path)],
            )))
            .w(px(DIFF_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(c.strong)
            .bg(c.panel)
            .overflow_hidden()
            .child(head)
            .child(body)
            .child(foot)
    }

    /// Row `i` and what hangs under it.
    fn line(&self, i: usize, current: Option<usize>, c: &'static Colors) -> Vec<AnyElement> {
        let s = &self.session;
        let row = &s.rows()[i];
        if row.kind == Kind::Hunk {
            let b = block_at(s.blocks(), i).map(|n| &s.blocks()[n]);
            return vec![self.hunk(i, row, b, block_at(s.blocks(), i) == current, c)];
        }
        let selected = i == s.cursor();
        let mut out = vec![code(row, selected, c).into_any_element()];
        if selected && let Some(e) = s.editor() {
            out.push(editor(e.text(), s.comment_at(i), row, c).into_any_element());
        } else if let Some(cm) = s.comment_at(i) {
            out.push(card(cm, c).into_any_element());
        }
        out
    }

    fn hunk(
        &self,
        i: usize,
        row: &Row,
        block: Option<&Block>,
        current: bool,
        c: &'static Colors,
    ) -> AnyElement {
        let s = &self.session;
        let path = s.selected().map_or("", |f| f.path.as_str());
        let mark = block.map_or(Mark::Pending, |b| s.marks().get(path, b));
        let first = block.is_some_and(|b| b.head == s.blocks()[0].head);
        div()
            .h(px(layout::HEAD))
            .flex_none()
            .px(px(12.))
            .pl(px(16.))
            .flex()
            .items_center()
            .gap(px(6.))
            .when(!first, |d| d.border_t_1().border_color(c.border))
            .text_color(c.muted)
            .font_family("Inter")
            .text_size(px(12.))
            .child(
                mono(row.text.clone())
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap(),
            )
            .when(mark == Mark::Pending && current, |d| {
                d.child(cap("a", c))
                    .child(t("review.hint.accept"))
                    .child(cap("r", c))
                    .child(t("review.hint.reject"))
            })
            .children(mark_label(mark, c))
            .id(("hunk", i))
            .into_any_element()
    }

    fn aside(&self, c: &'static Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let s = &self.session;
        let (add, del) = totals(s.files());
        let groups = s.groups();
        let files = div()
            .flex_none()
            .px(px(6.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .children(group("review.group.changes", &groups.changes, c, self, cx))
            .children(group(
                "review.group.untracked",
                &groups.untracked,
                c,
                self,
                cx,
            ));

        let name = s.selected().map_or("", |f| split_path(&f.path).1);
        let path = s.selected().map_or(String::new(), |f| f.path.clone());
        let blocks = div()
            .flex_none()
            .px(px(6.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .children(s.blocks().iter().enumerate().map(|(n, b)| {
                let mark = s.marks().get(&path, b);
                let on = block_at(s.blocks(), s.cursor()) == Some(n);
                let head = b.head;
                list_row(on, c)
                    .id(("block", n))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session.set_cursor(head);
                        this.session.down();
                        this.follow();
                        cx.notify();
                    }))
                    .text_size(px(12.))
                    .child(t_with("review.block.n", &[("n", &(n + 1).to_string())]))
                    .child(
                        mono(format!("-{} +{}", b.old, b.new))
                            .text_size(px(11.))
                            .text_color(c.muted),
                    )
                    .child(div().flex_1())
                    .child(
                        div().text_color(c.muted).child(
                            mark_label(mark, c)
                                .map(IntoElement::into_any_element)
                                .unwrap_or_else(|| t("review.mark.pending").into_any_element()),
                        ),
                    )
            }));

        let comments = div()
            .flex_none()
            .px(px(6.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(s.comments().iter().enumerate().map(|(n, cm)| {
                let id = cm.id.clone();
                let editing =
                    s.editor().is_some() && s.comment_at(s.cursor()).is_some_and(|o| o.id == cm.id);
                comment_item(cm, editing, c).child_delete(
                    n,
                    c,
                    move |this, cx| {
                        this.session.delete(&id);
                        cx.notify();
                    },
                    cx,
                )
            }));

        div()
            .id("review-aside")
            .role(Role::Region)
            .aria_label(SharedString::from(t("review.aside.label")))
            .w(px(ASIDE_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.panel)
            .overflow_hidden()
            .child(
                heading("review.files", &s.files().len().to_string(), c).child(
                    mono(delta_label(add, del))
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .ml_auto(),
                ),
            )
            .child(files)
            .child(rule(c))
            .child(heading("review.blocks", name, c))
            .child(blocks)
            .child(rule(c))
            .child(heading(
                "review.comments",
                &s.comments().len().to_string(),
                c,
            ))
            .child(comments)
            .child(div().flex_1())
            .child(self.send_area(c, cx))
    }

    fn send_area(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let s = &self.session;
        let gate = s.picker().gate(s.comments().len());
        let picked = s
            .picker()
            .agents()
            .iter()
            .find(|a| Some(a.terminal.as_str()) == s.picker().selected());
        let ready = matches!(gate, Gate::Ready(_));
        let warning = match (&gate, s.error()) {
            (Gate::Working(_), _) => {
                let agent = picked.map_or("", |a| a.label.as_str());
                Some(t_with("review.warn.busy", &[("agent", agent)]))
            }
            (_, Some(text)) => Some(text.to_string()),
            _ => None,
        };
        let agent = div()
            .id("agent")
            .flex_1()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .bg(c.panel)
            .text_size(px(12.))
            .role(Role::ComboBox)
            .aria_label(SharedString::from(t("review.for.label")))
            .on_click(cx.listener(|this, _, _, cx| {
                this.next_agent();
                cx.notify();
            }))
            .child(icon(Icon::Bot, 14.).text_color(c.muted))
            .children(match picked {
                Some(a) => vec![
                    mono(a.label.clone())
                        .font_weight(FontWeight::SEMIBOLD)
                        .into_any_element(),
                    div()
                        .text_color(c.muted)
                        .child(t(state_key(a.state)))
                        .into_any_element(),
                ],
                None => vec![
                    div()
                        .text_color(c.muted)
                        .child(t("review.agent.none"))
                        .into_any_element(),
                ],
            })
            .child(div().flex_1())
            .child(icon(Icon::ChevronDown, 14.).text_color(c.muted));
        div()
            .flex_none()
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_t_1()
            .border_color(c.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child(t("review.for")),
                    )
                    .child(agent),
            )
            .children(warning.map(|w| {
                div()
                    .id("review-status")
                    .role(Role::Status)
                    .min_h(px(48.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(StyledText::new(format!("! {w}")).with_highlights([(
                        0..1,
                        HighlightStyle {
                            color: Some(c.warn.into()),
                            font_weight: Some(FontWeight::SEMIBOLD),
                            ..Default::default()
                        },
                    )]))
            }))
            .child(
                div()
                    .id("send")
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.fg)
                    .bg(c.fg)
                    .text_color(c.panel)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!ready, |d| d.opacity(0.5))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.session.send();
                        cx.notify();
                    }))
                    .child(icon(Icon::Send, 14.))
                    .child(send_label(s.comments().len()))
                    .child(
                        div()
                            .h(px(16.))
                            .px(px(4.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.muted)
                            .font_family("JetBrains Mono")
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .child("⌘↵"),
                    ),
            )
    }

    /// The next agent that can be picked, wrapping around.
    fn next_agent(&mut self) {
        let list: Vec<String> = self
            .session
            .picker()
            .agents()
            .iter()
            .map(|a| a.terminal.clone())
            .collect();
        let at = self
            .session
            .picker()
            .selected()
            .and_then(|id| list.iter().position(|a| a == id))
            .map_or(0, |i| i + 1);
        for k in 0..list.len() {
            let id = &list[(at + k) % list.len()];
            if self.session.select_agent(id) {
                break;
            }
        }
    }
}

fn nav(i: Icon, label: &'static str, c: &Colors) -> Stateful<Div> {
    div()
        .id(label)
        .role(Role::Button)
        .aria_label(SharedString::from(t(label)))
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(c.muted)
        .child(icon(i, 14.).text_color(c.muted))
}

fn rule(c: &Colors) -> Div {
    div().h(px(1.)).flex_none().bg(c.border)
}

fn heading(key: &str, extra: &str, c: &Colors) -> Div {
    div()
        .h(px(36.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t(key)),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(extra.to_string()),
        )
}

/// One row of the aside's lists: 26 px, selected on `sel`.
fn list_row(selected: bool, c: &Colors) -> Div {
    div()
        .w_full()
        .h(px(26.))
        .flex_none()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .when(selected, |d| d.bg(c.sel))
        .text_color(c.fg)
}

fn group<C: ReviewCore + 'static>(
    key: &'static str,
    indices: &[usize],
    c: &'static Colors,
    view: &ReviewView<C>,
    cx: &mut Context<ReviewView<C>>,
) -> Vec<AnyElement> {
    if indices.is_empty() {
        return Vec::new();
    }
    let s = &view.session;
    let mut out = vec![
        div()
            .h(px(22.))
            .flex_none()
            .px(px(8.))
            .flex()
            .items_center()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.muted)
            .child(t(key))
            .into_any_element(),
    ];
    for &i in indices {
        let f = &s.files()[i];
        let (dir, name) = split_path(&f.path);
        let on = s.selected().is_some_and(|o| o.path == f.path);
        let path = f.path.clone();
        let stat = if f.untracked {
            t("review.untracked")
        } else if f.binary {
            t("review.binary")
        } else {
            delta_label(f.add, f.del)
        };
        out.push(
            list_row(on, c)
                .id(("file", i))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.session.select(&path);
                    this.scroll = 0.;
                    cx.notify();
                }))
                .child(
                    mono(status_letter(f))
                        .w(px(10.))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(c.muted),
                )
                .child(
                    mono("")
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(12.))
                        .flex()
                        .child(div().text_color(c.muted).child(dir.to_string()))
                        .child(name.to_string()),
                )
                .child(mono(stat).text_size(px(11.)).text_color(c.muted))
                .into_any_element(),
        );
    }
    out
}

fn comment_item(cm: &Comment, editing: bool, c: &Colors) -> CommentItem {
    let place = if editing {
        format!("{} · {}", cm.place(), t("review.comment.editing"))
    } else {
        cm.place()
    };
    CommentItem {
        place,
        text: cm.text.clone(),
        label: t_with("review.comment.delete", &[("place", &cm.place())]),
        hover: c.hover,
        muted: c.muted,
    }
}

struct CommentItem {
    place: String,
    text: String,
    label: String,
    hover: gpui::Rgba,
    muted: gpui::Rgba,
}

impl CommentItem {
    /// The card with its delete button wired to `on_delete`.
    fn child_delete<C: ReviewCore + 'static>(
        self,
        n: usize,
        _c: &Colors,
        on_delete: impl Fn(&mut ReviewView<C>, &mut Context<ReviewView<C>>) + 'static,
        cx: &mut Context<ReviewView<C>>,
    ) -> Div {
        div()
            .min_h(px(56.))
            .flex_none()
            .px(px(10.))
            .pt(px(8.))
            .pb(px(10.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(8.))
            .bg(self.hover)
            .child(
                div()
                    .h(px(20.))
                    .flex()
                    .items_center()
                    .child(mono(self.place).text_size(px(11.)).text_color(self.muted))
                    .child(
                        div()
                            .id(("delete", n))
                            .ml_auto()
                            .role(Role::Button)
                            .aria_label(SharedString::from(self.label))
                            .size(px(20.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(6.))
                            .text_color(self.muted)
                            .on_click(cx.listener(move |this, _, _, cx| on_delete(this, cx)))
                            .child(icon(Icon::X, 12.).text_color(self.muted)),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(self.text),
            )
    }
}

/// A code row: the two numbers, the marker and the text.
fn code(row: &Row, selected: bool, c: &Colors) -> Div {
    let (glyph, tone) = match row.kind {
        Kind::Add => ("+", Some(c.ok)),
        Kind::Del => ("−", Some(c.fail)),
        _ => ("", None),
    };
    let number = |n: u32| {
        div()
            .w(px(GUTTER))
            .flex_none()
            .pr(px(8.))
            .flex()
            .justify_end()
            .text_color(c.muted)
            .child(if n > 0 { n.to_string() } else { String::new() })
    };
    let changed = matches!(row.kind, Kind::Add | Kind::Del);
    div()
        .relative()
        .h(px(layout::ROW))
        .flex_none()
        .flex()
        .when(changed, |d| d.bg(c.hover))
        .when(selected, |d| {
            d.bg(c.sel).child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(3.))
                    .bg(c.fg),
            )
        })
        .child(number(row.old))
        .child(number(row.new))
        .child(
            div()
                .w(px(MARK))
                .flex_none()
                .flex()
                .justify_center()
                .children(tone.map(|t| {
                    div()
                        .text_color(t)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(glyph)
                })),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_color(if row.kind == Kind::Del { c.muted } else { c.fg })
                .child(row.text.replace('\t', "    ")),
        )
}

/// A saved comment under its line.
fn card(cm: &Comment, c: &Colors) -> Div {
    div()
        .mx(px(12.))
        .ml(px(INDENT))
        .my(px(4.))
        .h(px(36.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .font_family("Inter")
        .text_size(px(12.))
        .line_height(px(16.))
        .child(icon(Icon::MessageSquare, 14.).text_color(c.muted))
        .child(div().flex_1().child(cm.text.clone()))
        .child(div().text_color(c.muted).child(t_with(
            "review.comment.line",
            &[("n", &cm.line.to_string())],
        )))
}

/// The comment box under the line being commented.
fn editor(text: &str, existing: Option<&Comment>, row: &Row, c: &Colors) -> Div {
    let line = match row.kind {
        Kind::Del => row.old,
        _ => row.new,
    };
    let title = t_with("review.comment.on", &[("n", &line.to_string())]);
    let primary = if existing.is_some() {
        t("review.editor.save")
    } else {
        t("review.editor.add")
    };
    let confirm = if existing.is_some() {
        t("review.hint.save")
    } else {
        t("review.hint.add")
    };
    div()
        .mr(px(11.))
        .ml(px(INDENT - 1.))
        .my(px(5.))
        .h(px(124.))
        .flex_none()
        .p(px(0.))
        .rounded(px(9.))
        .border_1()
        .border_color(c.fg)
        .child(
            div()
                .size_full()
                .p(px(10.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.fg)
                .bg(c.panel)
                .font_family("Inter")
                .text_size(px(12.))
                .line_height(px(16.))
                .child(
                    div()
                        .h(px(16.))
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .child(title),
                )
                .child(
                    div()
                        .h(px(48.))
                        .py(px(4.))
                        .line_height(px(20.))
                        .child(text.to_string()),
                )
                .child(
                    div()
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .child(cap("↵", c))
                        .child(confirm)
                        .child(
                            button(t("review.editor.cancel"), false, c)
                                .ml_auto()
                                .text_color(c.fg),
                        )
                        .child(button(primary, true, c)),
                ),
        )
}

fn button(label: String, primary: bool, c: &Colors) -> Div {
    div()
        .h(px(24.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .text_size(px(12.))
        .line_height(px(16.))
        .when(primary, |d| {
            d.border_color(c.fg)
                .bg(c.fg)
                .text_color(c.panel)
                .font_weight(FontWeight::MEDIUM)
        })
        .when(!primary, |d| d.border_color(c.border))
        .child(label)
}
