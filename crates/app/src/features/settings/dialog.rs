//! The Settings dialog, 960×720, as the Settings board draws it.

use std::path::PathBuf;
use std::rc::Rc;

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Settings;
use aval_desktop_protocol::link::LinkState;
use aval_desktop_protocol::notify::NotifySettings;
use aval_desktop_protocol::path::socket_path;
use futures::StreamExt;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::controls::{self, MONO, Pick};
use super::field;
use super::search::search;
use super::sections::{Control, Row, Section, UpdateAction, app_rows, rows_with_sounds, status};
use super::sounds::{self, Read, Sounds};
use super::store::Store;
use crate::assets::Icon;
use crate::brand::{Brand, Tone, mark};
use crate::theme::colors::Colors;
use crate::theme::palette;
use aval_desktop_core::update::Update;

pub const WIDTH: f32 = 960.;
pub const HEIGHT: f32 = 720.;

pub enum SettingsEvent {
    /// Saved to `desktop.toml`; the app applies it.
    Changed(Settings),
    /// Esc or the close button.
    Dismissed,
    /// "Verlo ahora" in the water section (#26).
    WaterPreview,
    /// A button of Ajustes > App.
    Update(UpdateAction),
    /// Core stored this value of the sounds switch.
    Sounds(bool),
}

pub struct SettingsDialog {
    section: Section,
    store: Store,
    focus: FocusHandle,
    query: String,
    search_focus: FocusHandle,
    link: LinkState,
    socket: Option<PathBuf>,
    aval_path_focus: FocusHandle,
    app: App2,
    /// The Sonidos row: notify.toml's value, or core's `notify.get` once it answers.
    sounds: Sounds,
    /// The last `notify.get` or `notify.set` result: what a toggle sends back.
    notify: Option<NotifySettings>,
    /// Core's socket for `notify.*`; none keeps the switch on the file.
    notify_socket: Option<PathBuf>,
    /// `notify.get` answers applied.
    reads: usize,
    /// A `notify.set` is in flight: a click meanwhile is ignored.
    saving: bool,
    /// Ends the `notify.changed` reader when the dialog goes.
    hangup: Option<sounds::Hangup>,
}

/// The version, update and skipped version Ajustes > App shows.
struct App2 {
    version: String,
    update: Update,
    skipped: Option<String>,
}

/// What the Teclado and Conexión rows show beside the settings.
struct Live<'a> {
    window: &'a Window,
    light: bool,
    status: String,
    keymap: PathBuf,
    socket: String,
    aval_path_focus: FocusHandle,
    /// Ajustes > App: its rows now.
    app_rows: Vec<Row>,
    sounds: Sounds,
}

impl EventEmitter<SettingsEvent> for SettingsDialog {}

impl Focusable for SettingsDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SettingsDialog {
    /// Saves `next` and says so; a file that cannot be written keeps the old settings.
    fn pick(&mut self, next: Settings, cx: &mut Context<Self>) {
        match self.store.save(next.clone()) {
            Ok(true) => cx.emit(SettingsEvent::Changed(next)),
            Ok(false) => tracing::warn!("desktop.toml is invalid and is not overwritten"),
            Err(err) => tracing::warn!("desktop.toml not saved: {err}"),
        }
        cx.notify();
    }

    /// What is typed in the search field.
    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn new(section: Section, store: Store, cx: &mut Context<Self>) -> Self {
        SettingsDialog {
            section,
            store,
            focus: cx.focus_handle(),
            query: String::new(),
            search_focus: cx.focus_handle(),
            link: LinkState::Connecting,
            socket: socket_path(|k| std::env::var(k).ok()),
            aval_path_focus: cx.focus_handle(),
            sounds: Sounds::default(),
            notify: None,
            notify_socket: None,
            reads: 0,
            saving: false,
            hangup: None,
            app: App2 {
                version: env!("CARGO_PKG_VERSION").to_string(),
                update: Update::Idle,
                skipped: None,
            },
        }
    }

    /// The update machine moved; Ajustes > App shows it.
    pub fn set_update(
        &mut self,
        version: String,
        update: Update,
        skipped: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.app = App2 {
            version,
            update,
            skipped,
        };
        cx.notify();
    }

    /// How many `notify.get` answers the dialog has applied.
    pub fn sounds_reads(&self) -> usize {
        self.reads
    }

    /// What the Sonidos row shows now.
    pub fn sounds(&self) -> &Sounds {
        &self.sounds
    }

    /// notify.toml's value from disk, with the switch disabled: what a core
    /// without `notify.set` leaves.
    pub fn set_sounds(&mut self, on: bool, cx: &mut Context<Self>) {
        self.sounds = Sounds {
            on,
            ..Sounds::default()
        };
        cx.notify();
    }

    /// Asks core at `socket` for the notify settings; the switch follows the answer.
    pub fn read_sounds(&mut self, socket: Option<PathBuf>, cx: &mut Context<Self>) {
        let Some(socket) = socket else { return };
        self.notify_socket = Some(socket.clone());
        let task = cx.background_spawn(async move { sounds::read(&socket) });
        cx.spawn(async move |this, cx| {
            let (read, changes) = task.await;
            let _ = this.update(cx, |d, cx| {
                d.reads += 1;
                match read {
                    Read::Unsupported => {}
                    Read::Ready(settings) => {
                        d.sounds = Sounds {
                            on: settings.sound.enabled,
                            enabled: true,
                            note: None,
                        };
                        d.notify = Some(settings);
                    }
                    Read::Failed(why) => {
                        d.sounds.enabled = false;
                        d.sounds.note = Some(why);
                    }
                }
                cx.notify();
            });
            let Some((mut changes, hangup)) = changes else {
                return;
            };
            // The dialog keeps it: dropping the dialog closes the connection.
            if this.update(cx, |d, _| d.hangup = Some(hangup)).is_err() {
                return;
            }
            while let Some(settings) = changes.next().await {
                if this
                    .update(cx, |d, cx| d.notify_changed(settings, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// Core's `notify.changed`: the switch shows its value. A set in flight
    /// stays in flight, so the switch still takes no toggle until it returns.
    pub fn notify_changed(&mut self, settings: NotifySettings, cx: &mut Context<Self>) {
        let on = settings.sound.enabled;
        self.sounds = Sounds {
            on,
            enabled: true,
            note: None,
        };
        self.notify = Some(settings);
        cx.emit(SettingsEvent::Sounds(on));
        cx.notify();
    }

    /// Sends the last settings with `sound.enabled` flipped; the switch shows what core stored.
    pub fn toggle_sounds(&mut self, cx: &mut Context<Self>) {
        let (Some(socket), Some(last)) = (self.notify_socket.clone(), self.notify.clone()) else {
            return;
        };
        if !self.sounds.enabled || self.saving {
            return;
        }
        self.saving = true;
        let mut next = last;
        next.sound.enabled = !next.sound.enabled;
        let task = cx.background_spawn(async move { sounds::write(&socket, &next) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |d, cx| {
                d.saving = false;
                match result {
                    Ok(stored) => {
                        d.sounds.on = stored.sound.enabled;
                        d.sounds.note = None;
                        cx.emit(SettingsEvent::Sounds(d.sounds.on));
                        d.notify = Some(stored);
                    }
                    Err(why) => d.sounds.note = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The link to core changed; Conexión shows it.
    pub fn set_link(&mut self, link: LinkState, cx: &mut Context<Self>) {
        self.link = link;
        cx.notify();
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.store.settings().clone();
        let palette = palette(settings.appearance.theme, window.appearance());
        let c = palette.colors;
        let live = Live {
            window,
            light: palette.is_light(),
            status: status(&self.link),
            // docs/build.md: the keymap sits beside desktop.toml.
            keymap: self.store.path().with_file_name("desktop-keys.toml"),
            socket: self
                .socket
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            aval_path_focus: self.aval_path_focus.clone(),
            sounds: self.sounds.clone(),
            app_rows: app_rows(
                &self.app.version,
                &self.app.update,
                self.app.skipped.as_deref(),
            ),
        };
        div()
            .id("settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.emit(SettingsEvent::Dismissed);
                }
            }))
            .role(Role::Dialog)
            .aria_label(SharedString::from(t("settings.title")))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .flex()
            .flex_col()
            .rounded(px(16.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .child(header(&self.query, &self.search_focus, window, c, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(nav(self.section, c, cx))
                    .child(if self.query.trim().is_empty() {
                        content(self.section, &settings, c, &live, cx)
                    } else {
                        results(&self.query, &settings, c, &live, cx)
                    }),
            )
            .child(footer(c))
    }
}

fn header(
    query: &str,
    search_focus: &FocusHandle,
    window: &Window,
    c: &Colors,
    cx: &mut Context<SettingsDialog>,
) -> Div {
    div()
        .h(px(52.))
        .flex_none()
        .px(px(20.))
        // One extra top pixel puts a centred half pixel where Chrome rounds it (GPUI rounds toward zero).
        .pt(px(13.))
        .pb(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(c.border)
        .child(Icon::Gear.view(16.).text_color(c.muted))
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("settings.title")),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("search")
                .role(Role::SearchInput)
                .aria_label(SharedString::from(t("settings.search")))
                .w(px(240.))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .bg(c.panel)
                .text_color(c.muted)
                .on_click(
                    cx.listener(|dialog, _, window, cx| window.focus(&dialog.search_focus, cx)),
                )
                .child(Icon::Search.view(14.).text_color(c.muted))
                // A text field pads its text 2 px, as the board's input does.
                .child(
                    field::line(
                        "search-field",
                        query,
                        &t("settings.search"),
                        search_focus,
                        window,
                        c,
                    )
                    .pl(px(2.))
                    .text_size(px(12.))
                    .on_key_down(cx.listener(
                        |dialog, event: &KeyDownEvent, _, cx| {
                            if field::edit(&mut dialog.query, &event.keystroke) {
                                cx.notify();
                            }
                        },
                    )),
                ),
        )
        .child(
            div()
                .id("close")
                .role(Role::Button)
                .aria_label(SharedString::from(t("settings.close")))
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_color(c.muted)
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Dismissed)))
                .child(Icon::X.view(16.).text_color(c.muted)),
        )
}

fn nav(current: Section, c: &Colors, cx: &mut Context<SettingsDialog>) -> impl IntoElement {
    div()
        .id("nav")
        .role(Role::Navigation)
        .aria_label(SharedString::from(t("settings.nav")))
        .w(px(220.))
        .flex_none()
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .border_r_1()
        .border_color(c.border)
        .children(Section::ALL.into_iter().enumerate().map(|(i, section)| {
            let on = section == current;
            div()
                .id(("section", i))
                .role(Role::Tab)
                .aria_selected(on)
                .h(px(32.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(px(8.))
                .when(on, |d| d.bg(c.sel).text_color(c.fg))
                .when(!on, |d| d.text_color(c.muted).hover(|s| s.bg(c.hover)))
                .on_click(cx.listener(move |dialog, _, _, cx| {
                    dialog.section = section;
                    cx.notify();
                }))
                .child(
                    section
                        .icon()
                        .view(16.)
                        .text_color(if on { c.fg } else { c.muted }),
                )
                .child(section.title())
        }))
}

fn content(
    section: Section,
    settings: &Settings,
    c: &Colors,
    live: &Live,
    cx: &mut Context<SettingsDialog>,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(px(24.))
        .py(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(section.title()),
                )
                .children(section.hint().map(|hint| {
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(c.muted)
                        .child(hint)
                })),
        )
        .child(
            div().flex().flex_col().children(
                match section {
                    Section::App => live.app_rows.clone(),
                    _ => rows_with_sounds(section, settings, &live.sounds),
                }
                .into_iter()
                .map(|r| row(r, settings, c, live, cx)),
            ),
        )
}

/// The rows the search finds, under their section's title, or the empty state.
fn results(
    query: &str,
    settings: &Settings,
    c: &Colors,
    live: &Live,
    cx: &mut Context<SettingsDialog>,
) -> Div {
    let found = search(query, settings);
    let body = div()
        .flex_1()
        .min_w_0()
        .px(px(24.))
        .py(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.));
    if found.is_empty() {
        return body.child(
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(c.muted)
                .child(t("settings.search.empty")),
        );
    }
    body.children(found.into_iter().map(|(section, rows)| {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(15.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(section.title()),
            )
            .children(rows.into_iter().map(|r| row(r, settings, c, live, cx)))
    }))
}

fn row(
    row: Row,
    settings: &Settings,
    c: &Colors,
    live: &Live,
    cx: &mut Context<SettingsDialog>,
) -> Div {
    let dialog = cx.entity().downgrade();
    let picks = row.picks;
    let sounds_switch = row.toggles_sounds;
    let pick: Pick = Rc::new(move |i, _, cx| {
        if sounds_switch {
            dialog.update(cx, |d, cx| d.toggle_sounds(cx)).ok();
        } else if let Some(next) = picks.get(i).cloned() {
            dialog.update(cx, |d, cx| d.pick(next, cx)).ok();
        }
    });
    let card_lines = match &row.control {
        Control::Cards { options, .. } => Some(controls::card_lines(options.len())),
        _ => None,
    };
    let font_size = matches!(row.control, Control::Stepper { .. });
    let id = SharedString::from(row.title.clone());
    div()
        .h(px(match card_lines {
            Some(1) => 96.,
            // 64 px cards and 8 px gaps, 16 px above and below.
            Some(n) => (n * 72 + 24) as f32,
            None => 64.,
        }))
        // As in the header: Chrome rounds the centred half pixel down the page.
        .pt(px(1.))
        .flex()
        .items_center()
        .gap(px(24.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.title),
                )
                .when(!row.hint.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(c.muted)
                            .when(font_size, |d| {
                                d.child(mark(Brand::JetBrains, Tone::Brand, live.light, 12.))
                            })
                            .child(div().flex_1().min_w_0().child(row.hint)),
                    )
                }),
        )
        .child(match row.control {
            Control::Segmented { options, selected } => {
                controls::segmented(id, &options, selected, &pick, c).into_any_element()
            }
            Control::Cards {
                options,
                selected,
                dark_only,
            } => controls::cards(id, &options, selected, &dark_only, live.light, &pick, c)
                .into_any_element(),
            Control::Switch { on, enabled } => {
                controls::switch(id, on, enabled, &pick, c).into_any_element()
            }
            Control::Stepper { value } => controls::stepper(
                &value,
                t("settings.appearance.font_size.smaller"),
                t("settings.appearance.font_size.larger"),
                t("settings.appearance.font_size.decrease"),
                t("settings.appearance.font_size.increase"),
                &pick,
                c,
            )
            .into_any_element(),
            Control::Button { label } => controls::button(label, c)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::WaterPreview)))
                .into_any_element(),
            Control::OpenFile { label } => {
                let keymap = live.keymap.clone();
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(12.))
                    .child(mono_path(live.keymap.display().to_string(), c))
                    .child(
                        controls::button(label, c)
                            .on_click(move |_, _, cx| cx.open_with_system(&keymap)),
                    )
                    .into_any_element()
            }
            Control::Status => div()
                .flex_none()
                .text_size(px(12.))
                .child(live.status.clone())
                .into_any_element(),
            Control::Actions(actions) => div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .children(actions.into_iter().map(|(action, label)| {
                    controls::button(label, c).on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(SettingsEvent::Update(action));
                    }))
                }))
                .into_any_element(),
            Control::Percent(percent) => div()
                .flex_none()
                .text_size(px(12.))
                .font_family(MONO)
                .text_color(c.muted)
                .child(t_with(
                    "settings.app.percent",
                    &[("percent", &percent.to_string())],
                ))
                .into_any_element(),
            Control::Address => mono_path(live.socket.clone(), c).into_any_element(),
            Control::Field { value } => {
                let current = settings.clone();
                div()
                    .id("aval-path")
                    .role(Role::TextInput)
                    .aria_label(id)
                    .w(px(240.))
                    .h(px(28.))
                    .flex_none()
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.panel)
                    .text_size(px(12.))
                    .font_family(MONO)
                    .on_click(cx.listener(|dialog, _, window, cx| {
                        window.focus(&dialog.aval_path_focus, cx)
                    }))
                    .child(
                        field::line(
                            "aval-path-field",
                            &value,
                            "",
                            &live.aval_path_focus,
                            live.window,
                            c,
                        )
                        .on_key_down(cx.listener(
                            move |dialog, event: &KeyDownEvent, _, cx| {
                                let mut next = current.clone();
                                if field::edit(&mut next.core.aval_path, &event.keystroke) {
                                    dialog.pick(next, cx);
                                }
                            },
                        )),
                    )
                    .into_any_element()
            }
        })
}

/// A path in JetBrains Mono, muted, cut at the row's width.
fn mono_path(path: String, c: &Colors) -> Div {
    div()
        .max_w(px(320.))
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_family(MONO)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(path)
}

fn footer(c: &Colors) -> Div {
    div()
        .h(px(44.))
        .flex_none()
        .px(px(20.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(c.border)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(div().flex_1().child(t("settings.footer.saved")))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c.border)
                        .child(t("settings.footer.esc")),
                )
                .child(t("settings.footer.to_close")),
        )
}
