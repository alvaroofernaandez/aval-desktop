//! Notes y lecciones (#50): the notes of the project's `.aval/notes.md`, by kind. The
//! reads are injected, like the other pages', so tests never touch a socket.

use std::path::PathBuf;
use std::sync::Arc;

use aval_desktop_core::hub::{Load, serves};
use aval_desktop_core::hub_notes::{
    Draft, Kind, Lesson, MAX_BODY, MAX_BYTES, MAX_DAYS, MAX_NOTES, Notes, Problem, Verdict,
    add_args, days, lesson_add_args, looks_secret, propose_args, proposed, test_args, test_payload,
    verdict,
};
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::i18n::{Locale, active_locale, format_date, format_number, t, t_with};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::{LessonsLs, NotesLs};
use gpui::{
    Context, Div, FocusHandle, FontWeight, Keystroke, Role, SharedString, Stateful, Window, div,
    prelude::*, px, relative,
};

use super::maintenance::counted;
use super::overview::placeholder;
use super::runner::Job;
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::features::settings::field::{edit, line};
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// The reads of the page.
#[derive(Clone)]
pub struct NotesReads {
    /// None when core does not serve `notes.ls`.
    pub notes: Read<Option<Notes>>,
    /// None when core does not serve `lessons.ls`.
    pub lessons: Read<Option<Vec<Lesson>>>,
}

/// What the page has read so far.
pub struct NotesPage {
    pub reads: NotesReads,
    pub list: Load<Notes>,
    pub lessons: Load<Vec<Lesson>>,
    /// The lesson opened, by name.
    pub open: Option<String>,
    /// The command typed to test it, what the CLI said and the lessons Insights proposed.
    pub test_text: String,
    pub verdict: Option<Verdict>,
    pub proposed: Option<usize>,
    pub test_focus: FocusHandle,
    /// The lesson being written, its three fields' focus and why the last Guardar failed.
    pub draft: Option<Draft>,
    pub draft_focus: [FocusHandle; 3],
    pub draft_error: Option<String>,
    /// The form: the kind picked, what is typed and why the last Añadir did not save.
    pub kind: Kind,
    pub text: String,
    pub error: Option<String>,
    pub focus: FocusHandle,
}

impl NotesPage {
    /// Nothing read yet; `open_hub` swaps in the real reads before the page shows.
    pub fn unread(
        focus: FocusHandle,
        test_focus: FocusHandle,
        draft_focus: [FocusHandle; 3],
    ) -> NotesPage {
        NotesPage {
            draft: None,
            draft_focus,
            draft_error: None,
            test_text: String::new(),
            verdict: None,
            proposed: None,
            test_focus,
            kind: Kind::Next,
            text: String::new(),
            error: None,
            focus,
            reads: NotesReads {
                notes: Arc::new(|| Err("no reads".to_string())),
                lessons: Arc::new(|| Err("no reads".to_string())),
            },
            list: Load::Loading,
            lessons: Load::Loading,
            open: None,
        }
    }
}

/// The real reads: core at `socket`, for the repository holding `cwd`.
pub fn real(socket: Option<PathBuf>, cwd: Option<String>) -> NotesReads {
    let lessons_socket = socket.clone();
    let notes = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let cwd = cwd.clone().ok_or("no-folder")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "notes.ls") {
            return Ok(None);
        }
        let rows = conn.call(&NotesLs { cwd }).map_err(|e| e.to_string())?;
        Ok(Some(Notes::new(
            rows.into_iter()
                .map(|r| (r.date, r.kind, r.text, r.evidence)),
        )))
    });
    let lessons = Arc::new(move || {
        let sock = lessons_socket.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "lessons.ls") {
            return Ok(None);
        }
        let rows = conn.call(&LessonsLs {}).map_err(|e| e.to_string())?;
        Ok(Some(
            rows.into_iter()
                .map(|r| Lesson {
                    name: r.name,
                    paths: r.paths,
                    commands: r.commands,
                    body: r.body,
                })
                .collect(),
        ))
    });
    NotesReads { notes, lessons }
}

impl HubView {
    /// Reads `notes.ls` in the background; the page shows a placeholder meanwhile.
    pub fn read_notes(&mut self, cx: &mut Context<Self>) {
        self.read_lessons(cx);
        self.notes.list = Load::Loading;
        let read = self.notes.reads.notes.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.notes.list = match read {
                    Ok(Some(list)) => Load::Ready(list),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: notes not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Reads `lessons.ls`; a failure here leaves the notes as they are.
    pub fn read_lessons(&mut self, cx: &mut Context<Self>) {
        self.notes.lessons = Load::Loading;
        let read = self.notes.reads.lessons.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.notes.lessons = match read {
                    Ok(Some(list)) => Load::Ready(list),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: lessons not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Probar: runs the typed command through `aval lesson test`.
    pub fn test_lesson(&mut self, cx: &mut Context<Self>) {
        let (Some(name), command) = (self.notes.open.clone(), self.notes.test_text.trim()) else {
            return;
        };
        if command.is_empty() {
            return;
        }
        // The CLI reads the payload from a file: it has no flag for the command.
        let payload = test_payload(command);
        let file =
            std::env::temp_dir().join(format!("aval-lesson-{}-{name}.json", std::process::id()));
        let job = Job::plain(test_args(&name, &file.to_string_lossy()));
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move {
            let out = match std::fs::write(&file, payload) {
                Ok(()) => runner(&job),
                Err(e) => Outcome {
                    code: None,
                    stdout: String::new(),
                    stderr: e.to_string(),
                },
            };
            let _ = std::fs::remove_file(&file);
            out
        });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| {
                view.notes.verdict = Some(verdict(&out));
                cx.notify();
            });
        })
        .detach();
    }

    /// Revisar: `aval insights --propose` (it writes a patch, so only on this press), then
    /// the Insights dialog for what it proposed; none says so instead.
    pub fn review_lessons(&mut self, cx: &mut Context<Self>) {
        let mut job = Job::plain(propose_args());
        job.cwd = self.folder.clone();
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| {
                let count = proposed(&out);
                view.notes.proposed = Some(count);
                if count > 0 {
                    view.open_lessons(count, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lección nueva: opens an empty draft, or drops the one open.
    pub fn toggle_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = &mut self.notes;
        n.draft_error = None;
        n.draft = match n.draft {
            Some(_) => None,
            None => {
                window.focus(&n.draft_focus[0], cx);
                Some(Draft::default())
            }
        };
        cx.notify();
    }

    /// Guardar: `aval lesson add` with the body in a temp file; the CLI decides, and on
    /// exit 0 the lessons are read again.
    pub fn save_draft(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.notes.draft.clone().filter(Draft::ready) else {
            return;
        };
        if looks_secret(&draft.body) {
            self.notes.draft_error = Some(t("hub.notes.secret"));
            return cx.notify();
        }
        self.notes.draft_error = None;
        let runner = self.runner.clone();
        let cwd = self.folder.clone();
        let task = cx.background_spawn(async move {
            let file = std::env::temp_dir().join(format!("aval-lesson-{}.md", std::process::id()));
            std::fs::write(&file, &draft.body).map_err(|e| e.to_string())?;
            let mut job = Job::plain(lesson_add_args(&draft, &file.to_string_lossy()));
            job.cwd = cwd;
            let out = runner(&job);
            let _ = std::fs::remove_file(&file);
            Ok::<_, String>(out)
        });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| {
                match out {
                    Ok(out) if out.ok() => {
                        view.notes.draft = None;
                        view.read_lessons(cx);
                    }
                    Ok(out) => {
                        let why = out.stderr.trim();
                        let why = if why.is_empty() {
                            out.stdout.trim()
                        } else {
                            why
                        };
                        view.notes.draft_error = Some(why.to_string());
                    }
                    Err(why) => view.notes.draft_error = Some(why),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The draft card: its three fields, size meter, trigger chip, what is wrong and Guardar.
    fn draft_card(
        &self,
        d: &Draft,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let problems = d.problems();
        // Fields only while typing in one; otherwise the card is the summary the board draws.
        let editing = self.notes.draft_focus.iter().any(|f| f.is_focused(window));
        let over = problems.iter().any(|p| matches!(p, Problem::TooLong(_)));
        let locale = active_locale();
        let full = d.chars() as f32 / MAX_BODY as f32;
        let tone = if problems.is_empty() { c.fg } else { c.fail };
        let field = |id: &'static str, text: &str, hint: String, i: usize| {
            div()
                .id(SharedString::from(format!("{id}-box")))
                .on_click(cx.listener(move |this, _, window, cx| {
                    window.focus(&this.notes.draft_focus[i], cx)
                }))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .rounded(px(6.))
                .border_1()
                .border_color(c.border)
                .child(line(id, text, &hint, &self.notes.draft_focus[i], window, c))
        };
        let alert = |text: String| div().text_size(px(12.)).text_color(c.fail).child(text);
        div()
            .id("lesson-draft")
            .on_click(
                cx.listener(|this, _, window, cx| window.focus(&this.notes.draft_focus[0], cx)),
            )
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_dashed()
            .border_color(c.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(t("hub.lessons.new")),
                    )
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .bg(c.warn_bg)
                            .text_color(c.warn)
                            .text_size(px(11.))
                            .child(t("hub.lessons.draft")),
                    )
                    .child(
                        div()
                            .ml_auto()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(48.))
                                    .h(px(4.))
                                    .rounded(px(2.))
                                    .bg(c.border)
                                    .overflow_hidden()
                                    .child(div().h(px(4.)).w(relative(full.min(1.))).bg(if over {
                                        c.fail
                                    } else {
                                        c.fg
                                    })),
                            )
                            .child(small(
                                format!(
                                    "{}/{}",
                                    grouped(locale, d.chars()),
                                    grouped(locale, MAX_BODY)
                                ),
                                c,
                            )),
                    ),
            )
            .when(editing, |b| {
                b.child(field("draft-name", &d.name, t("hub.lessons.draft.name"), 0))
                    .child(field(
                        "draft-command",
                        &d.command,
                        t("hub.lessons.draft.command"),
                        1,
                    ))
                    .child(field("draft-body", &d.body, t("hub.lessons.draft.body"), 2))
            })
            .when(!d.command.trim().is_empty(), |b| {
                b.child(
                    div().flex().child(
                        mono(&format!("/{}/", d.command.trim()), c)
                            .px(px(6.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(if problems.contains(&Problem::MatchesAll) {
                                c.fail
                            } else {
                                c.border
                            })
                            .text_color(tone),
                    ),
                )
            })
            .children(problems.iter().map(|p| {
                alert(match p {
                    Problem::TooLong(n) => t_with(
                        "hub.lessons.too_long",
                        &[
                            ("chars", &grouped(locale, *n)),
                            ("max", &grouped(locale, MAX_BODY)),
                        ],
                    ),
                    Problem::MatchesAll => t("hub.lessons.matches_all"),
                })
            }))
            .children(self.notes.draft_error.clone().map(alert))
            .when(editing, |b| {
                b.child(
                    div()
                        .id("lesson-save")
                        .role(Role::Button)
                        .aria_label(SharedString::from(t("hub.lessons.save")))
                        .h(px(28.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .bg(c.fg)
                        .text_color(c.panel)
                        .when(!d.ready(), |b| b.opacity(0.5))
                        .on_click(cx.listener(|this, _, _, cx| this.save_draft(cx)))
                        .child(t("hub.lessons.save")),
                )
            })
    }

    /// Opens the lesson `name`, or closes it when it is the open one.
    pub fn toggle_lesson(&mut self, name: &str, cx: &mut Context<Self>) {
        let same = self.notes.open.as_deref() == Some(name);
        self.notes.open = (!same).then(|| name.to_string());
        cx.notify();
    }

    /// The card of the lessons of `~/.claude/lessons`, each with how full its body is.
    fn lessons_card(&self, window: &Window, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let body = match &self.notes.lessons {
            Load::Loading => placeholder(c),
            Load::Failed(why) => {
                self.read_failed(why, "hub-retry-lessons", Self::read_lessons, c, cx)
            }
            Load::Unsupported => div().text_color(c.muted).child(t("hub.needs_newer")),
            Load::Ready(list) if list.is_empty() => {
                div().text_color(c.muted).child(t("hub.lessons.empty"))
            }
            Load::Ready(list) => div().flex().flex_col().gap(px(2.)).children(
                list.iter()
                    .map(|l| self.lesson_row(l, window, c, cx))
                    .collect::<Vec<_>>(),
            ),
        };
        div()
            .w(px(400.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("hub.lessons.card")),
                    )
                    .child(mono("~/.claude/lessons", c))
                    .child(
                        div()
                            .id("lesson-new")
                            .role(Role::Button)
                            .aria_label(SharedString::from(t("hub.lessons.new")))
                            .ml_auto()
                            .h(px(24.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.border)
                            .text_size(px(12.))
                            .hover(|s| s.bg(c.hover))
                            .on_click(
                                cx.listener(|this, _, window, cx| this.toggle_draft(window, cx)),
                            )
                            .child(t("hub.lessons.new")),
                    ),
            )
            .child(self.insights_banner(c, cx))
            .child(body)
            .children(
                self.notes
                    .draft
                    .as_ref()
                    .map(|d| self.draft_card(d, window, c, cx)),
            )
    }

    /// "Probar con un comando": a field, Probar and what the CLI said.
    fn lesson_test(&self, window: &Window, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let n = &self.notes;
        let verdict = n.verdict.as_ref().map(|v| match v {
            Verdict::Fires => (c.ok, t("hub.lessons.fires")),
            Verdict::Quiet => (c.muted, t("hub.lessons.quiet")),
            Verdict::Error(why) => (c.fail, why.clone()),
        });
        div()
            .ml(px(20.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(small(t("hub.lessons.try"), c))
                    .child(mono("aval lesson test", c)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .id("lesson-field")
                            .on_click(cx.listener(|this, _, window, cx| {
                                window.focus(&this.notes.test_focus, cx)
                            }))
                            .flex_1()
                            .min_w_0()
                            .h(px(28.))
                            .px(px(8.))
                            .flex()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.border)
                            .child(line(
                                "lesson-text",
                                &n.test_text,
                                "git push origin main",
                                &n.test_focus,
                                window,
                                c,
                            )),
                    )
                    .child(
                        div()
                            .id("lesson-test")
                            .role(Role::Button)
                            .aria_label(SharedString::from(t("hub.lessons.test")))
                            .h(px(28.))
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.border)
                            .hover(|s| s.bg(c.hover))
                            .on_click(cx.listener(|this, _, _, cx| this.test_lesson(cx)))
                            .child(t("hub.lessons.test")),
                    ),
            )
            .children(
                verdict.map(|(color, text)| div().text_size(px(12.)).text_color(color).child(text)),
            )
    }

    /// The Insights banner and Revisar; after a Revisar that found nothing, it says so.
    fn insights_banner(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let none = self.notes.proposed == Some(0);
        div()
            .p(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(
                        match self.notes.proposed {
                            Some(n) if n > 0 => counted("hub.lessons.proposed", n),
                            _ => t("hub.lessons.banner"),
                        },
                    ))
                    .child(small(t("hub.lessons.insights"), c))
                    .when(none, |d| d.child(small(t("hub.lessons.none"), c))),
            )
            .child(
                div()
                    .id("lessons-review")
                    .flex_none()
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("hub.lessons.review")))
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .bg(c.fg)
                    .text_color(c.panel)
                    .on_click(cx.listener(|this, _, _, cx| this.review_lessons(cx)))
                    .child(t("hub.lessons.review")),
            )
    }

    /// One lesson: its name, how full its body is, what triggers it; opened, its body.
    fn lesson_row(
        &self,
        l: &Lesson,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let open = self.notes.open.as_deref() == Some(l.name.as_str());
        let name = l.name.clone();
        let locale = active_locale();
        let full = l.chars() as f32 / MAX_BODY as f32;
        let fill = if full > 1. {
            c.fail
        } else if full >= 2. / 3. {
            c.warn
        } else {
            c.fg
        };
        let chips = l
            .commands
            .iter()
            .map(|p| format!("/{p}/"))
            .chain(l.paths.iter().cloned())
            .map(|text| {
                mono(&text, c)
                    .px(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .py(px(4.))
            .child(
                div()
                    .id(SharedString::from(format!("lesson-{}", l.name)))
                    .role(Role::Button)
                    .aria_label(SharedString::from(l.name.clone()))
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_lesson(&name, cx)))
                    .child(div().w(px(12.)).text_color(c.muted).child(if open {
                        "▾"
                    } else {
                        "▸"
                    }))
                    .child(div().flex_1().min_w_0().truncate().child(l.name.clone()))
                    .child(
                        div()
                            .w(px(48.))
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(c.border)
                            .overflow_hidden()
                            .child(div().h(px(4.)).w(relative(full.min(1.))).bg(fill)),
                    )
                    .child(small(
                        format!(
                            "{}/{}",
                            grouped(locale, l.chars()),
                            grouped(locale, MAX_BODY)
                        ),
                        c,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .pl(px(20.))
                    .children(chips),
            )
            .when(open, |d| {
                d.child(
                    div()
                        .ml(px(20.))
                        .pl(px(8.))
                        .border_l_2()
                        .border_color(c.border)
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(l.body.clone()),
                )
                .child(self.lesson_test(window, c, cx))
            })
    }

    /// Añadir: saves the typed note with `aval notes add`, unless it looks like a secret.
    pub fn notes_submit(&mut self, cx: &mut Context<Self>) {
        let text = self.notes.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        if looks_secret(&text) {
            self.notes.error = Some(t("hub.notes.secret"));
            return cx.notify();
        }
        self.notes.error = None;
        let mut job = Job::plain(add_args(self.notes.kind, &text, None));
        job.cwd = self.folder.clone();
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| {
                if out.ok() {
                    view.notes.text.clear();
                    view.read_notes(cx);
                } else {
                    let why = out.stderr.trim();
                    let why = if why.is_empty() {
                        out.stdout.trim()
                    } else {
                        why
                    };
                    view.notes.error = Some(why.to_string());
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A key in the form: Enter adds, Backspace and characters edit the text.
    pub fn notes_key(&mut self, ks: &Keystroke, window: &Window, cx: &mut Context<Self>) {
        if let Some(i) = self
            .notes
            .draft_focus
            .iter()
            .position(|f| f.is_focused(window))
        {
            if ks.key == "enter" {
                return self.save_draft(cx);
            }
            if let Some(d) = self.notes.draft.as_mut() {
                let field = match i {
                    0 => &mut d.name,
                    1 => &mut d.command,
                    _ => &mut d.body,
                };
                if edit(field, ks) {
                    self.notes.draft_error = None;
                    cx.notify();
                }
            }
            return;
        }
        if self.notes.test_focus.is_focused(window) {
            if ks.key == "enter" {
                return self.test_lesson(cx);
            }
            if edit(&mut self.notes.test_text, ks) {
                self.notes.verdict = None;
                cx.notify();
            }
            return;
        }
        if ks.key == "enter" {
            return self.notes_submit(cx);
        }
        if edit(&mut self.notes.text, ks) {
            self.notes.error = None;
            cx.notify();
        }
    }

    /// The form: kind toggle, the field and Añadir.
    fn notes_form(&self, window: &Window, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let n = &self.notes;
        let blocked = n.error.is_some();
        let kinds = Kind::ALL.map(|kind| {
            let on = kind == n.kind;
            div()
                .id(SharedString::from(format!("note-kind-{}", kind.word())))
                .role(Role::Button)
                .aria_label(SharedString::from(kind.short()))
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .when(on, |d| d.bg(c.fg).text_color(c.panel))
                .when(!on, |d| d.text_color(c.muted).hover(|s| s.bg(c.hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.notes.kind = kind;
                    cx.notify();
                }))
                .child(kind.short())
        });
        div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("hub.notes.add_title")),
                    )
                    .child(div().flex().gap(px(2.)).children(kinds)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("note-field")
                            .on_click(cx.listener(|this, _, window, cx| {
                                window.focus(&this.notes.focus, cx)
                            }))
                            .flex_1()
                            .min_w_0()
                            .h(px(32.))
                            .px(px(10.))
                            .flex()
                            .rounded(px(8.))
                            .border_1()
                            .border_color(if blocked { c.fail } else { c.border })
                            .child(line(
                                "note-text",
                                &n.text,
                                &t("hub.notes.placeholder"),
                                &n.focus,
                                window,
                                c,
                            )),
                    )
                    .child(
                        div()
                            .id("note-add")
                            .role(Role::Button)
                            .aria_label(SharedString::from(t("hub.notes.add")))
                            .h(px(32.))
                            .px(px(12.))
                            .flex()
                            .items_center()
                            .rounded(px(8.))
                            .bg(c.fg)
                            .text_color(c.panel)
                            .font_weight(FontWeight::MEDIUM)
                            .when(blocked, |b| b.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| this.notes_submit(cx)))
                            .child(t("hub.notes.add")),
                    ),
            )
            .children(
                n.error
                    .as_ref()
                    .map(|e| div().text_size(px(12.)).text_color(c.fail).child(e.clone())),
            )
    }

    /// The card of the project's notes: by kind, then how full the file is.
    pub(super) fn notes_page(
        &self,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = match &self.notes.list {
            Load::Loading => placeholder(c),
            Load::Failed(why) => self.read_failed(why, "hub-retry-notes", Self::read_notes, c, cx),
            Load::Unsupported => div().text_color(c.muted).child(t("hub.needs_newer")),
            Load::Ready(list) if list.notes.is_empty() => {
                div().text_color(c.muted).child(t("hub.notes.empty"))
            }
            Load::Ready(list) => div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(Kind::ALL.map(|kind| group(list, kind, c)))
                .child(limits(list, c)),
        };
        div()
            .flex()
            .gap(px(16.))
            .items_start()
            .child(
                div()
                    .w(px(500.))
                    .p(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t("hub.notes.title")),
                            )
                            .child(mono(".aval/notes.md", c))
                            .child(small(t("hub.notes.ignored"), c)),
                    )
                    .child(small(t("hub.notes.lede"), c))
                    .child(body)
                    .child(self.notes_form(window, c, cx)),
            )
            .child(self.lessons_card(window, c, cx))
    }
}

/// `n` grouped by thousands the way the board writes it (`1.200`): the es-ES rule of
/// `format_number` leaves four digits alone, so the lesson limit would read `1200`.
fn grouped(locale: Locale, n: usize) -> String {
    let text = format_number(Locale::EnUs, n as f64, 0);
    match locale {
        Locale::EsEs => text.replace(',', "."),
        Locale::EnUs => text,
    }
}

fn small(text: String, c: &'static Colors) -> Div {
    div().text_size(px(12.)).text_color(c.muted).child(text)
}

fn mono(text: &str, c: &'static Colors) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(11.))
        .text_color(c.muted)
        .child(text.to_string())
}

/// One kind: its title with a dot and the count, then its notes newest first.
fn group(list: &Notes, kind: Kind, c: &'static Colors) -> Div {
    let notes = list.of(kind);
    if notes.is_empty() {
        return div();
    }
    let dot = match kind {
        Kind::Next => c.warn,
        Kind::Gotcha => c.fail,
        Kind::Decision => c.ok,
    };
    let rows = notes.iter().map(|n| {
        let at = days(&n.date).map_or(0, |d| d * 86_400);
        div()
            .h(px(22.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(format_date(active_locale(), at, 0)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .child(n.text.clone()),
            )
            .children(n.evidence.as_deref().map(|e| {
                mono(e, c)
                    .max_w(px(160.))
                    .truncate()
                    .px(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
            }))
    });
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(20.))
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().size(px(6.)).rounded_full().bg(dot))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(kind.label()),
                )
                .child(small(notes.len().to_string(), c)),
        )
        .children(rows)
}

/// How full the file is: notes, bytes and the age of the oldest, each with its bar.
fn limits(list: &Notes, c: &'static Colors) -> Div {
    let today = (unix_now() / 86_400) as i64;
    let l = list.limits(today);
    let locale = active_locale();
    let kib = format_number(locale, l.bytes as f64 / 1024., 1);
    let mut cols = vec![
        (
            t_with(
                "hub.notes.limit.count",
                &[
                    ("count", &l.count.to_string()),
                    ("max", &MAX_NOTES.to_string()),
                ],
            ),
            l.count as f32 / MAX_NOTES as f32,
        ),
        (
            t_with("hub.notes.limit.bytes", &[("kb", &kib)]),
            l.bytes as f32 / MAX_BYTES as f32,
        ),
    ];
    if let Some(age) = l.oldest {
        cols.push((
            t_with(
                "hub.notes.limit.age",
                &[("days", &age.to_string()), ("max", &MAX_DAYS.to_string())],
            ),
            age as f32 / MAX_DAYS as f32,
        ));
    }
    let cols = cols.into_iter().map(|(text, full)| {
        // Past two thirds the bar turns warn: the CLI is about to drop the oldest.
        let fill = if full >= 2. / 3. { c.warn } else { c.fg };
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .whitespace_nowrap()
                    .child(text),
            )
            .child(
                div()
                    .mt(px(3.))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(c.border)
                    .overflow_hidden()
                    .child(div().h(px(4.)).w(relative(full.min(1.))).bg(fill)),
            )
    });
    div()
        .mt(px(6.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().flex().gap(px(12.)).children(cols))
        .child(small(t("hub.notes.stale"), c))
}
