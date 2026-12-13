//! The welcome panel (Onboarding board): a header with the three steps, one
//! step's body and a footer. The rules live in `aval_desktop_core::onboarding`;
//! this draws them and says what was chosen.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::onboarding::{
    CheckState, Failure, Next, Project, Responds, Setup, Source, Status, Step, Value,
};
use aval_desktop_core::settings::{KeyStyle, Theme};
use gpui::{
    AnyElement, Context, EventEmitter, FontWeight, IntoElement, Render, Role, SharedString, Window,
    WindowAppearance, div, prelude::*, px, relative,
};

use super::intro;
use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::motion::Clock;
use crate::theme::palette;

pub const WIDTH: f32 = 720.;
pub const HEIGHT: f32 = 580.;
const MONO: &str = "JetBrains Mono";

/// What the welcome asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum OnboardingEvent {
    /// "Saltar configuración": close it, seen.
    Skip,
    /// "Abrir espacio": the chosen project, or none, as the first space.
    Open(Option<Project>),
    Retry,
    ChooseAval,
    /// "Elegir otra carpeta…".
    ChooseFolder,
    Theme(Theme),
    Keys(KeyStyle),
    /// "Probar": show the leader island.
    TryLeader,
}

pub struct OnboardingView {
    pub setup: Setup,
    /// The shared clock's time when the intro began; `None` until its first frame.
    intro_from: Option<u64>,
    /// The intro reached its last frame and stops asking for frames.
    intro_rest: bool,
    /// Stands in for the window's size: a capture drawn in tiles sees only a tile's.
    viewport: Option<(f32, f32)>,
}

impl EventEmitter<OnboardingEvent> for OnboardingView {}

impl OnboardingView {
    pub fn new(setup: Setup) -> Self {
        OnboardingView {
            setup,
            intro_from: None,
            intro_rest: false,
            viewport: None,
        }
    }

    /// Lays the intro out for a `w` x `h` window whatever the real one measures.
    pub fn with_viewport(mut self, w: f32, h: f32) -> Self {
        self.viewport = Some((w, h));
        self
    }

    pub fn skip(&mut self, cx: &mut Context<Self>) {
        cx.emit(OnboardingEvent::Skip);
    }

    /// "Saltar intro" or "Tomar el control": on to step 1.
    pub fn end_intro(&mut self, cx: &mut Context<Self>) {
        self.setup.end_intro();
        cx.notify();
    }

    /// "Repetir": the intro plays again from its first frame.
    pub fn replay(&mut self, cx: &mut Context<Self>) {
        self.intro_from = None;
        self.intro_rest = false;
        self.setup.intro = true;
        cx.notify();
    }

    /// The intro is on its last frame.
    pub fn intro_resting(&self) -> bool {
        self.intro_rest
    }

    /// The intro's frame: where the cells are and how much of the name is typed. Under reduced
    /// motion it is the last frame at once; it asks the clock for frames only until then.
    fn intro_frame(&mut self, cx: &mut gpui::App) -> ([intro::Dot; 24], usize) {
        if !self.intro_rest {
            match Clock::sample(cx) {
                None => self.intro_rest = true,
                Some(now) => {
                    let from = *self.intro_from.get_or_insert(now);
                    let t = now.saturating_sub(from);
                    if t >= intro::READY_MS {
                        self.intro_rest = true;
                    } else {
                        return (intro::dots(t), intro::typed(t));
                    }
                }
            }
        }
        (intro::final_frame(), intro::WORD.len())
    }

    pub fn back(&mut self, cx: &mut Context<Self>) {
        self.setup.flow.back();
        cx.notify();
    }

    /// "Continuar" or, on the last step, "Abrir espacio".
    pub fn proceed(&mut self, cx: &mut Context<Self>) {
        if !self.setup.can_continue() {
            return;
        }
        if let Next::Open(project) = self.setup.on_continue() {
            cx.emit(OnboardingEvent::Open(project));
        }
        cx.notify();
    }

    pub fn pick_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.setup.theme = theme;
        cx.emit(OnboardingEvent::Theme(theme));
        cx.notify();
    }

    pub fn pick_keys(&mut self, style: KeyStyle, cx: &mut Context<Self>) {
        self.setup.keys = style;
        cx.emit(OnboardingEvent::Keys(style));
        cx.notify();
    }

    pub fn pick_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        self.setup.pick_folder(index);
        cx.notify();
    }

    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.setup.retry();
        cx.emit(OnboardingEvent::Retry);
        cx.notify();
    }
}

fn source_text(source: Source) -> String {
    t(match source {
        Source::Homebrew => "onboarding.source.homebrew",
        Source::Path => "onboarding.source.path",
        Source::Chosen => "onboarding.source.chosen",
    })
}

/// The value a passing row shows.
pub fn value_text(value: &Value) -> String {
    match value {
        Value::Installed { source, path } => format!("{} · {path}", source_text(*source)),
        Value::Version(v) if v == "dev" => t("onboarding.value.dev"),
        Value::Version(v) => format!("aval {v}"),
        Value::Yes => t("onboarding.value.yes"),
        Value::Responds(Responds::Instant) => t("onboarding.value.instant"),
        Value::Responds(Responds::Ms(ms)) => {
            t_with("onboarding.value.ms", &[("ms", &ms.to_string())])
        }
    }
}

/// The line under the rows; empty when a row failed (the row speaks).
pub fn status_text(status: Status) -> String {
    match status {
        Status::Searching => t("onboarding.searching"),
        Status::Checking => t("onboarding.checking"),
        Status::Connected => t("onboarding.connected"),
        Status::Failed => String::new(),
    }
}

/// The one plain line of a failing row.
pub fn failure_text(failure: &Failure) -> String {
    match failure {
        Failure::NotFound => t("onboarding.fail.not_found"),
        Failure::TooOld => aval_desktop_core::i18n::error_text("version"),
        Failure::Unreadable => t("onboarding.fail.unreadable"),
        Failure::Refused => t("onboarding.fail.refused"),
        Failure::Unreachable => t("onboarding.fail.unreachable"),
    }
}

const CHECK_KEYS: [&str; 4] = [
    "onboarding.check.installed",
    "onboarding.check.version",
    "onboarding.check.compatible",
    "onboarding.check.responds",
];

fn step_key(step: Step) -> &'static str {
    match step {
        Step::Connect => "onboarding.step.connect",
        Step::Theme => "onboarding.step.theme",
        Step::Space => "onboarding.step.space",
    }
}

fn button(
    id: &'static str,
    label: String,
    primary: bool,
    enabled: bool,
    c: &'static Colors,
) -> gpui::Stateful<gpui::Div> {
    let (bg, fg) = if !enabled {
        (c.sel, c.muted)
    } else if primary {
        (c.fg, c.win)
    } else {
        (c.raised, c.fg)
    };
    div()
        .id(id)
        .role(Role::Button)
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(bg)
        .text_color(fg)
        .child(label)
}

fn link(id: &'static str, label: String, c: &'static Colors) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .role(Role::Button)
        .text_color(c.muted)
        .underline()
        .child(label)
}

impl Render for OnboardingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.setup.theme, window.appearance()).colors;
        if self.setup.intro {
            return self.intro(c, window, cx).into_any_element();
        }
        let step = self.setup.flow.step;
        let body = match step {
            Step::Connect => self.connect(c, cx),
            Step::Theme => self.theme_step(c, window.appearance(), cx),
            Step::Space => self.space_step(c, cx),
        };
        let can = self.setup.can_continue();
        let last = step == Step::Space;
        let next = button(
            "ob-next",
            t(if last {
                "onboarding.open_space"
            } else {
                "onboarding.next"
            }),
            true,
            can,
            c,
        )
        .when(can, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.proceed(cx)))
        });
        let back = button(
            "ob-back",
            t("onboarding.back"),
            false,
            step != Step::Connect,
            c,
        )
        .when(step != Step::Connect, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.back(cx)))
        });
        div()
            .absolute()
            .inset_0()
            .bg(c.win)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .flex()
            .justify_center()
            .pt(px(120.))
            .child(
                div()
                    .id("onboarding")
                    .role(Role::Dialog)
                    .aria_label(SharedString::from(t("onboarding.title")))
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .flex()
                    .flex_col()
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .child(self.header(c, cx))
                    .child(div().flex_1().min_h_0().p(px(24.)).child(body))
                    .child(
                        div()
                            .h(px(64.))
                            .px(px(24.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .border_t_1()
                            .border_color(c.border)
                            .child(div().text_color(c.muted).child(t_with(
                                "onboarding.count",
                                &[("n", &step.number().to_string())],
                            )))
                            .child(div().flex().gap(px(8.)).child(back).child(next)),
                    ),
            )
            .into_any_element()
    }
}

impl OnboardingView {
    /// The first scene: the dot field sweeping behind the promise. It plays
    /// only when motion allows it; the window decides that when it mounts.
    fn intro(
        &mut self,
        c: &'static Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (cells, letters) = self.intro_frame(cx);
        let size = window.viewport_size();
        let (w, h) = self
            .viewport
            .unwrap_or((f32::from(size.width), f32::from(size.height)));
        let place = intro::layout(w, h);
        let mark = cells.iter().map(|d| {
            let mut fill = c.fg;
            fill.a = if d.lit { 1.0 } else { 0.0 };
            div()
                .absolute()
                .left(px(d.x * intro::CELL + 4.))
                .top(px(d.y * intro::CELL + 4.))
                .size(px(12.))
                .rounded_full()
                .bg(fill)
        });
        // The tagline waits for the whole name.
        let tagline = letters == intro::WORD.len();
        div()
            .id("onboarding-intro")
            .role(Role::Dialog)
            .aria_label(SharedString::from(t("onboarding.title")))
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(c.win)
            .text_color(c.fg)
            .font_family("Inter")
            .child(
                div()
                    .absolute()
                    .left(px(place.origin.0))
                    .top(px(place.origin.1))
                    .w(px(f32::from(intro::GRID.0) * intro::CELL))
                    .h(px(f32::from(intro::GRID.1) * intro::CELL))
                    .children(mark)
                    .child(
                        div()
                            .absolute()
                            .left(px(intro::mark_left(&cells) * intro::CELL))
                            .top(px(26. * intro::CELL))
                            .whitespace_nowrap()
                            .font_family(MONO)
                            .text_size(px(20.))
                            .child(intro::WORD[..letters].to_string()),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .left(px(place.column.0))
                    .w(px(place.column.1))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(24.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .opacity(if tagline { 1. } else { 0. })
                            .child(
                                div()
                                    .font_family(MONO)
                                    .text_size(px(11.))
                                    .text_color(c.muted)
                                    .child(t("onboarding.intro.badge")),
                            )
                            .child(
                                div()
                                    .text_size(px(28.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t("onboarding.intro.headline")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.))
                            .child(
                                button(
                                    "ob-replay-intro",
                                    t("onboarding.intro.replay"),
                                    false,
                                    true,
                                    c,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.replay(cx))),
                            )
                            .child(
                                button("ob-skip-intro", t("onboarding.intro.skip"), false, true, c)
                                    .on_click(cx.listener(|this, _, _, cx| this.end_intro(cx))),
                            )
                            .child(
                                button(
                                    "ob-take-control",
                                    t("onboarding.intro.take_control"),
                                    true,
                                    true,
                                    c,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.end_intro(cx))),
                            ),
                    ),
            )
    }
}

impl OnboardingView {
    fn header(&self, c: &'static Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.setup.flow.step;
        let steps = [Step::Connect, Step::Theme, Step::Space];
        div()
            .h(px(56.))
            .px(px(24.))
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(c.border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .children(steps.map(|s| {
                        let on = s == current;
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_color(if on { c.fg } else { c.muted })
                            .child(div().size(px(8.)).rounded_full().bg(if on {
                                c.fg
                            } else {
                                c.strong
                            }))
                            .child(t(step_key(s)))
                    })),
            )
            .child(
                link("ob-skip", t("onboarding.skip"), c)
                    .on_click(cx.listener(|this, _, _, cx| this.skip(cx))),
            )
    }

    fn connect(&self, c: &'static Colors, cx: &mut Context<Self>) -> AnyElement {
        let rows = CHECK_KEYS
            .iter()
            .zip(&self.setup.check.rows)
            .map(|(key, state)| {
                let (glyph, tone, text) = match state {
                    CheckState::Ok(value) => ("√", c.ok, value_text(value)),
                    CheckState::Fail(failure) => ("×", c.fail, failure_text(failure)),
                    CheckState::Pending | CheckState::Skipped => ("·", c.muted, String::new()),
                };
                div()
                    .h(px(44.))
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .border_b_1()
                    .border_color(c.border)
                    .child(
                        div()
                            .w(px(14.))
                            .font_family(MONO)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tone)
                            .child(glyph),
                    )
                    .child(div().flex_1().child(t(key)))
                    .child(div().text_color(c.muted).child(text))
            });
        let status = self.setup.check.status();
        let failed = status == Status::Failed;
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(heading(t("onboarding.connect.title")))
            .child(div().flex().flex_col().children(rows))
            .when(status != Status::Failed, |d| {
                let tone = if status == Status::Connected {
                    c.ok
                } else {
                    c.muted
                };
                d.child(div().text_color(tone).child(status_text(status)))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .when(failed, |d| {
                        d.child(
                            button("ob-retry", t("onboarding.retry"), false, true, c)
                                .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
                        )
                    })
                    .child(
                        link("ob-choose-aval", t("onboarding.choose_aval"), c).on_click(
                            cx.listener(|_, _, _, cx| cx.emit(OnboardingEvent::ChooseAval)),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn theme_step(
        &self,
        c: &'static Colors,
        appearance: WindowAppearance,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let themes = [
            (Theme::Dark, "onboarding.theme.dark"),
            (Theme::Light, "onboarding.theme.light"),
            (Theme::System, "onboarding.theme.system"),
        ];
        let keys = [
            (KeyStyle::Standard, "onboarding.keys.standard"),
            (KeyStyle::Vim, "onboarding.keys.vim"),
        ];
        let theme = self.setup.theme;
        let style = self.setup.keys;
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(heading(t("onboarding.theme.title")))
            .child(div().text_color(c.muted).child(t("onboarding.theme.hint")))
            .child(label(t("onboarding.theme.label"), c))
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .children(themes.map(|(value, key)| {
                        let on = value == theme;
                        div()
                            .id(("ob-theme", value as usize))
                            .role(Role::RadioButton)
                            .flex_1()
                            .h(px(116.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .p(px(8.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(if on { c.fg } else { c.border })
                            .bg(if on { c.sel } else { c.panel })
                            .child(theme_preview(value, appearance))
                            .child(
                                div()
                                    .h(px(20.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t(key))
                                    .when(on, |d| d.child(Icon::Check.view(14.).text_color(c.fg))),
                            )
                            .on_click(cx.listener(move |this, _, _, cx| this.pick_theme(value, cx)))
                    })),
            )
            .child(label(t("onboarding.keys.label"), c))
            .child(div().flex().gap(px(8.)).children(keys.map(|(value, key)| {
                button(
                    if value == KeyStyle::Standard {
                        "ob-keys-standard"
                    } else {
                        "ob-keys-vim"
                    },
                    t(key),
                    value == style,
                    true,
                    c,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_keys(value, cx)))
            })))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(label(t("onboarding.leader.label"), c))
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.border)
                            .font_family(MONO)
                            .child(t("onboarding.leader.chord")),
                    )
                    .child(
                        link("ob-try-leader", t("onboarding.leader.try"), c).on_click(
                            cx.listener(|_, _, _, cx| cx.emit(OnboardingEvent::TryLeader)),
                        ),
                    ),
            )
            .into_any_element()
    }

    fn space_step(&self, c: &'static Colors, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.setup.projects.iter().enumerate().map(|(i, p)| {
            let on = i == self.setup.folder;
            div()
                .id(("ob-folder", i))
                .role(Role::RadioButton)
                .h(px(52.))
                .flex_none()
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(8.))
                .bg(if on { c.sel } else { c.raised })
                .child(
                    div()
                        .size(px(14.))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(if on { c.fg } else { c.strong }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::MEDIUM).child(p.name.clone()))
                        .child(
                            div()
                                .truncate()
                                .text_color(c.muted)
                                .font_family(MONO)
                                .text_size(px(11.))
                                .child(p.path.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(3.))
                        .children(p.dots.map(|d| {
                            div()
                                .size(px(6.))
                                .rounded(px(2.))
                                .bg(if d { c.fg } else { c.strong })
                        })),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_color(c.muted)
                        .child(t_with(
                            "onboarding.space.days",
                            &[("n", &p.days.to_string())],
                        )),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_folder(i, cx)))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(heading(t("onboarding.space.title")))
            .child(div().text_color(c.muted).child(t("onboarding.space.hint")))
            .when(!self.setup.projects.is_empty(), |d| {
                d.child(label(t("onboarding.space.projects"), c)).child(
                    // Bounded by the card, so the footer is never covered.
                    div()
                        .id("ob-projects")
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .overflow_y_scroll()
                        .children(rows),
                )
            })
            .child(
                link("ob-choose-folder", t("onboarding.space.other"), c)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(OnboardingEvent::ChooseFolder))),
            )
            .into_any_element()
    }
}

/// A small window in the colours of `theme` (Onboarding board, `th.*`): three panes over the
/// theme's window colour. `System` is dark on the left half and light on the right.
fn theme_preview(theme: Theme, appearance: WindowAppearance) -> impl IntoElement {
    let scene = |t: Theme| {
        let c = palette(t, appearance).colors;
        // (x, y, w, h) of the board's 200 x 80 drawing.
        let pane = |x: f32, y: f32, w: f32, h: f32, edge| {
            div()
                .absolute()
                .left(relative(x / 200.))
                .top(relative(y / 80.))
                .w(relative(w / 200.))
                .h(relative(h / 80.))
                .rounded(px(4.))
                .border_1()
                .border_color(edge)
                .bg(c.panel)
        };
        let line = |y: f32, w: f32| {
            div()
                .absolute()
                .left(relative(62. / 200.))
                .top(relative(y / 80.))
                .w(relative(w / 200.))
                .h(px(2.))
                .bg(c.muted)
        };
        div()
            .absolute()
            .inset_0()
            .bg(c.win)
            .child(pane(6., 10., 42., 63., c.border))
            .child(pane(54., 10., 80., 63., c.strong))
            .child(pane(140., 10., 53., 29., c.border))
            .child(pane(140., 44., 53., 29., c.border))
            .child(line(22., 40.))
            .child(line(30., 56.))
            .child(line(38., 28.))
    };
    let base = if theme == Theme::System {
        Theme::Dark
    } else {
        theme
    };
    div()
        .relative()
        .h(px(72.))
        .flex_none()
        .rounded(px(6.))
        .overflow_hidden()
        .child(scene(base))
        .when(theme == Theme::System, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(relative(0.5))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(relative(2.))
                            .child(scene(Theme::Light)),
                    ),
            )
        })
}

fn heading(text: String) -> impl IntoElement {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn label(text: String, c: &'static Colors) -> impl IntoElement {
    div().text_color(c.muted).text_size(px(12.)).child(text)
}
