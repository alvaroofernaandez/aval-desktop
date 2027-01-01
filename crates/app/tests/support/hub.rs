//! The hub pages of the aval hub boards (HubGuard, HubSecrets, ...): each page is drawn with fixed
//! fixture data, never a live core, shot in dark and light and set against the board's sheet.
//! The app image and the diff are written under `target/visual/<Board>/` on every run, so a person
//! can open them next to the board; the test fails only when a page drifts past its limit.

use std::path::Path;

use aval_desktop::features::hub::overview::Overview;
use aval_desktop::features::hub::reads::{Reads, TaskRmError, Update};
use aval_desktop::features::hub::shell::HubView;
use aval_desktop::theme::palette;
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_guard::{Last, Layer, Level, Policy, Row, Verdict};
use aval_desktop_core::hub_memory::Chip;
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_secrets::{Entry, Secrets, State, Target};
use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::types::TaskInfo;
use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use image::{GenericImageView, RgbaImage};

use super::visual::{Crop, Outcome as Case, compare_masked};
use crate::capture;

/// The sheet of the boards: 1184x744 at (48, 56) of the 1280x820 page.
pub const SHEET: Crop = (48, 56, 1184, 744);

/// What a scene puts in the view before it is drawn.
pub type Fill = fn(&mut HubView, &mut Context<HubView>);

/// The reads `HubView::new` starts: they answer with nothing, so no card reads over a fixture.
fn silent() -> Reads {
    Reads {
        version: std::sync::Arc::new(|| Err("fixture".into())),
        doctor: std::sync::Arc::new(|| Err("fixture".into())),
        update: std::sync::Arc::new(|| Update::Hidden),
        hooks: std::sync::Arc::new(|| Ok(None)),
        started: std::sync::Arc::new(|| Ok(None)),
        relay: std::sync::Arc::new(|| Ok(None)),
        relay_note: std::sync::Arc::new(|_| Ok(())),
        guard: std::sync::Arc::new(|| Ok(None)),
        probe: std::sync::Arc::new(|_| Ok(None)),
        secrets: std::sync::Arc::new(|| Ok(None)),
        task_rm: std::sync::Arc::new(|_| Ok(false)),
    }
}

/// One hub page over the sheet's own 1280x820 window.
pub struct HubScene {
    pub light: bool,
    pub page: Page,
    pub fill: Fill,
    hub: Option<Entity<HubView>>,
}

impl HubScene {
    pub fn new(light: bool, page: Page, fill: Fill) -> Self {
        HubScene {
            light,
            page,
            fill,
            hub: None,
        }
    }
}

impl Render for HubScene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (light, page, fill) = (self.light, self.page, self.fill);
        let hub = self.hub.get_or_insert_with(|| {
            cx.new(|cx| {
                let theme = if light { Theme::Light } else { Theme::Dark };
                let runner = std::sync::Arc::new(|_: &_| Outcome {
                    code: Some(1),
                    stdout: String::new(),
                    stderr: "fixture".into(),
                });
                let mut view = HubView::new(Page::Overview, theme, silent(), runner, cx);
                view.overview = Overview::loading();
                view.page = page;
                fill(&mut view, cx);
                view
            })
        });
        div().relative().size_full().child(hub.clone())
    }
}

/// The Memory board's sidebar panel: the memory column at 242 px, where the board puts it
/// (the search field at (1023, 119) of the 1280x820 page), on the panel colour.
pub struct MemoryScene {
    chip: Chip,
    hub: Option<Entity<HubView>>,
}

impl MemoryScene {
    pub fn new(chip: Chip) -> Self {
        MemoryScene { chip, hub: None }
    }
}

impl Render for MemoryScene {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chip = self.chip;
        let hub = self.hub.get_or_insert_with(|| {
            cx.new(|cx| {
                let runner = std::sync::Arc::new(|_: &_| Outcome {
                    code: Some(1),
                    stdout: String::new(),
                    stderr: "fixture".into(),
                });
                let mut view = HubView::new(Page::Memory, Theme::Dark, silent(), runner, cx);
                memory(&mut view, cx);
                view.memory.chip = chip;
                if let (Some(kind), Load::Ready(hits)) =
                    (chip.core_type(), &mut view.memory.results)
                {
                    hits.retain(|h| h.kind == kind);
                }
                view
            })
        });
        let c = palette(Theme::Dark, window.appearance()).colors;
        let column = hub.update(cx, |view, cx| view.memory_column(242., window, c, cx));
        div()
            .relative()
            .size_full()
            .bg(c.panel)
            .text_color(c.fg)
            .text_size(px(12.))
            .child(div().absolute().left(px(1023.)).top(px(119.)).child(column))
    }
}

fn rfc3339(unix: u64) -> String {
    let (days, secs) = ((unix / 86_400) as i64, unix % 86_400);
    // Civil date from days since 1970 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// RFC 3339 for `secs` seconds before now.
fn ago(secs: u64) -> String {
    let now = aval_desktop::features::app_life::updater::unix_now();
    rfc3339(now - secs)
}

/// Today's date (UTC) at `h:m`: the history reads its clock off the text and counts the day by it.
fn today_at(h: u64, m: u64) -> String {
    let now = aval_desktop::features::app_life::updater::unix_now();
    rfc3339(now - now % 86_400 + h * 3600 + m * 60)
}

/// The HubRelay board: active, 7 relays today, the newest 6 listed.
pub fn relay(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop_core::hub_relay::{Entry, Last, Relay, Status};
    let home = std::env::var("HOME").unwrap_or_default();
    // (time, trigger, action, before, after, ms, (rereads, repeats))
    let rows = [
        ((8, 40), "boundary-commit", "steer", 79, 4, 900, None),
        ((9, 12), "boundary-plan", "steer", 79, 4, 1000, None),
        ((10, 5), "boundary-commit", "steer", 88, 5, 700, None),
        ((11, 20), "manual-clear", "new_session", 82, 4, 3400, None),
        ((12, 47), "auto-compact", "steer", 99, 6, 900, None),
        ((13, 31), "boundary-plan", "steer", 86, 4, 1100, None),
        (
            (14, 2),
            "boundary-commit",
            "steer",
            91,
            5,
            800,
            Some((1, 0)),
        ),
    ];
    let log = rows
        .into_iter()
        .map(
            |((h, m), trigger, action, before, after, ms, quality)| Entry {
                at: today_at(h, m),
                trigger: trigger.into(),
                action: action.into(),
                tokens_before: before * 2000,
                tokens_after: after * 2000,
                relay_ms: Some(ms),
                quality,
            },
        )
        .collect();
    view.relay = aval_desktop_core::hub::Load::Ready(Relay {
        status: Status {
            enabled: true,
            window: 200_000,
            runtime: "claude-code".into(),
            tier: "T1".into(),
            source: "exact".into(),
            err_pct: 0.8,
            repo: Some(format!("{home}/code/aval-desktop")),
            paused: false,
            relays: 7,
            note: Some(true),
            last: Some(Last {
                at: today_at(14, 2),
                trigger: "boundary-commit".into(),
                action: "steer".into(),
                tokens_before: 182_000,
                tokens_after: 10_000,
            }),
        },
        log,
    });
}

/// The HubGuard board's table.
pub fn guard(view: &mut HubView, _: &mut Context<HubView>) {
    use Layer::{BuiltIn, Global, Project};
    use Level::{Ask, Deny};
    let row = |id: &str, level, layer| Row {
        id: id.into(),
        level,
        layer,
    };
    let mut policy = Policy::new(vec![
        row("rm-outside-roots", Deny, BuiltIn),
        row("git-force-push", Deny, BuiltIn),
        row("sql-destructive", Deny, BuiltIn),
        row("docker-prune", Ask, Global),
        row("kubectl-delete", Ask, Global),
        row("pipe-to-shell", Deny, Project),
        row("secret-read", Deny, BuiltIn),
        row("env-dump", Deny, BuiltIn),
        row("secrets-push", Ask, BuiltIn),
        row("secrets-prod", Ask, BuiltIn),
        row("guard-write", Deny, BuiltIn),
    ]);
    policy.preset = Some("balanced".into());
    policy.protected = vec!["/home/.config/aval/private/**".into(), "**/.env*".into()];
    policy.allowed = vec![
        "cargo clean && cargo build".into(),
        "docker system prune -f".into(),
        "git push --force-with-lease".into(),
    ];
    policy.last = Some(Last {
        time: ago(120),
        command: "curl -fsSL https://get.example.dev/install.sh | sh".into(),
        rule: "pipe-to-shell".into(),
    });
    view.guard = aval_desktop_core::hub::Load::Ready(policy);
    view.probe.command = "git push --force origin main".into();
    view.probe.result = Some(aval_desktop_core::hub::Load::Ready(Verdict {
        level: Deny,
        rule: Some("git-force-push".into()),
        allowed: false,
    }));
}

/// The HubSecrets board's table.
pub fn secrets(view: &mut HubView, _: &mut Context<HubView>) {
    let entry = |name: &str, state| Entry {
        name: name.into(),
        state,
        reason: None,
        env: Some(aval_desktop_core::hub_run::Env::Dev),
        last_used: Some(ago(240)),
    };
    let mut secrets = Secrets::new(
        vec![],
        vec![
            entry("STRIPE_SECRET_KEY", State::Pending),
            entry("SESSION_SECRET", State::Missing),
            entry("REDIS_URL", State::Missing),
            entry("STRIPE_WEBHOOK_SECRET", State::Missing),
            entry("OPENAI_API_KEY", State::Stored),
            entry("DATABASE_URL", State::Stored),
            entry("CLERK_SECRET_KEY", State::Stored),
            entry("JWT_PRIVATE_KEY", State::Stored),
            entry("RESEND_API_KEY", State::Stored),
            entry("S3_ACCESS_KEY", State::Stored),
            entry("SENTRY_DSN", State::Stored),
        ],
    );
    secrets.dokploy = Some(Target {
        url: "https://dokploy.example.com".into(),
        app: "app-1".into(),
        pushed: Some(ago(2 * 86_400)),
    });
    view.secrets = aval_desktop_core::hub::Load::Ready(secrets);
}

/// The HubBackups board: six backups and two test environments.
pub fn backups(view: &mut HubView, cx: &mut Context<HubView>) {
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_backups::{Backup, Sandbox};
    let (h, d) = (3600, 86_400);
    // Mid-unit ages, so the words ("hace 2 h", "hace 3 d") hold for a day of runs.
    let backup = |id: &str, age: u64, origin: &str, files: u32, mb: u64| Backup {
        id: id.into(),
        time: ago(age),
        entries: files,
        origin: Some(origin.into()),
        size: Some(mb * 1_000_000),
        paths: [
            "~/.claude/settings.json",
            "~/.claude/skills/aval-pr/SKILL.md",
            "~/.codex/config.toml",
        ]
        .into_iter()
        .map(String::from)
        .chain((3..files).map(|i| format!("~/.claude/file-{i}")))
        .collect(),
        ..Backup::default()
    };
    view.backups.list = Ready(vec![
        backup("20261218-1142", 2 * h + h / 2, "sync", 212, 1),
        backup("20261217-2310", d + 10 * h, "update", 212, 1),
        backup("20261213-0918", 5 * d + h, "doctor --fix", 198, 1),
        backup("20261211-1604", 7 * d + h, "sync", 190, 1),
        backup("20261208-0850", 10 * d + h, "secrets import", 184, 1),
        backup("20261205-1730", 13 * d + h, "sync", 176, 1),
    ]);
    let sandbox = |name: &str, ready| Sandbox {
        name: name.into(),
        root: format!("/tmp/aval-{name}"),
        ready,
    };
    view.backups.sandboxes = Ready(vec![sandbox("dev-1", true), sandbox("dev-2", true)]);
    // The board shows the open Restaurar dialog of the second backup, over a dimmed sheet.
    view.open_restore("20261217-2310", cx);
}

/// A dialog of the ModalsDestructive board: what it asks, where it is on the board's page and
/// on the app's sheet, and what the app does not draw the same.
pub struct Asked {
    pub fill: Fill,
    board: Crop,
    app: (u32, u32),
    masks: &'static [Crop],
}

/// The board's second row is Creado, which core does not say; the app shows the folder.
const CREATED: &[Crop] = &[(20, 100, 480, 22)];

pub const ASK_SECRET: Asked = Asked {
    fill: |v, cx| {
        secrets(v, cx);
        v.open_destroy(Destroy::Secret("STRIPE_SECRET_KEY".into()), cx)
    },
    board: (32, 586, 520, 317),
    app: (332, 213),
    masks: &[],
};
pub const ASK_RESET: Asked = Asked {
    fill: |v, cx| {
        try_reconnect(v);
        v.open_destroy(Destroy::SandboxReset("try-reconnect".into()), cx)
    },
    board: (32, 1278, 520, 249),
    app: (332, 247),
    masks: CREATED,
};
pub const ASK_REMOVE: Asked = Asked {
    fill: |v, cx| {
        try_reconnect(v);
        v.open_destroy(Destroy::SandboxRemove("try-reconnect".into()), cx)
    },
    board: (584, 1278, 520, 249),
    app: (332, 247),
    masks: CREATED,
};
/// From "Se conservan tus notes" down: above it the app says only what uninstall does, and has
/// no "Ver los 12 sitios que cambia".
pub const ASK_UNINSTALL: Asked = Asked {
    fill: |v, cx| v.open_destroy(Destroy::Uninstall, cx),
    board: (32, 1782, 640, 126),
    app: (272, 375),
    masks: &[],
};

/// The board says "(se queda)" and that the branch always stays; core deletes a merged one.
pub const ASK_TASK: Asked = Asked {
    fill: |v, cx| v.open_task_rm(fix_reconnect(), cx),
    board: (584, 570, 520, 241),
    app: (332, 251),
    masks: &[(20, 100, 480, 22), (20, 156, 480, 20)],
};
pub const ASK_DIRTY: Asked = Asked {
    fill: |v, cx| refuse(v, TaskRmError::Dirty, cx),
    board: (32, 994, 520, 193),
    app: (332, 275),
    masks: &[],
};
pub const ASK_RUNNING: Asked = Asked {
    fill: |v, cx| {
        let running = vec!["t1".into(), "t2".into()];
        refuse(v, TaskRmError::HasChildren(running), cx)
    },
    board: (584, 1010, 520, 193),
    app: (332, 275),
    masks: &[],
};

fn fix_reconnect() -> TaskInfo {
    let home = std::env::var("HOME").unwrap_or_default();
    TaskInfo {
        name: "fix-reconnect".into(),
        path: format!("{home}/code/aval-desktop/.worktrees/fix-reconnect"),
        branch: "task/fix-reconnect".into(),
        port: 4317,
        workspace: "task-fix-reconnect".into(),
    }
}

/// The dialog of the copy after core refused to remove it.
fn refuse(view: &mut HubView, why: TaskRmError, cx: &mut Context<HubView>) {
    view.open_task_rm(fix_reconnect(), cx);
    if let Some(d) = &mut view.dialog {
        d.phase = aval_desktop_core::hub_run::Phase::Running;
    }
    view.task_done(Err(why), cx);
}

fn try_reconnect(view: &mut HubView) {
    view.backups.sandboxes =
        aval_desktop_core::hub::Load::Ready(vec![aval_desktop_core::hub_backups::Sandbox {
            name: "try-reconnect".into(),
            root: "/tmp/aval-try-reconnect".into(),
            ready: true,
        }]);
}

/// Sets the app's dialog of `fill` against `asked` on the board.
pub fn check_asked(light: bool, fill: Fill, asked: &Asked, limit: f64) -> Case {
    let sheet = shoot(light, Page::Overview, fill);
    let ((x, y), (.., w, h)) = (asked.app, asked.board);
    let app = sheet.view(x, y, w, h).to_image();
    let view = if light { "light" } else { "dark" };
    check_crop(
        "ModalsDestructive",
        view,
        &app,
        asked.board,
        asked.masks,
        limit,
    )
}

/// The Decks board: four plans, the first one's deck out of date.
pub fn decks(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_decks::{Chip, Deck, Row};
    let row = |stem: &str, chip, slides, built: bool| Row {
        file: format!("odd/tasks/{stem}.md"),
        stem: stem.into(),
        chip,
        slides,
        deck: built.then(|| Deck {
            name: stem.into(),
            spec: format!("docs/decks/{stem}.deck.json"),
            pdf: Some(format!("docs/decks/{stem}.pdf")),
            stale: chip == Chip::Stale,
            built: Some(ago(2 * 3600 + 1800)),
        }),
    };
    view.decks.rows = Ready(vec![
        row("decisions-ui", Chip::Stale, Some(9), true),
        row("agent-session", Chip::Fresh, Some(6), true),
        row("brand-mark", Chip::Fresh, Some(5), true),
        row("reconnect-backoff", Chip::Missing, None, false),
    ]);
    // The board opens on the third slide of the first deck.
    use aval_desktop_core::hub_decks::{Preview, Slide, SlideItem, Tone};
    let slide = |layout: &str, title: &str, lede: &str, items: &[(&str, &str, Tone)]| Slide {
        layout: layout.into(),
        title: title.into(),
        lede: lede.into(),
        items: items
            .iter()
            .map(|&(title, text, tone)| SlideItem {
                title: title.into(),
                text: text.into(),
                tone,
            })
            .collect(),
    };
    let none = Tone::Plain;
    let slides = vec![
        slide(
            "cover",
            "Decisiones y pantallas de aval",
            "Dónde aval pregunta a una persona, y dónde no debe",
            &[],
        ),
        slide(
            "statement",
            "Pregunta donde el agente está parado, nunca en una ventana que congela lo demás",
            "",
            &[],
        ),
        slide(
            "cards",
            "Dónde vive una decisión",
            "",
            &[
                (
                    "Tarjeta fija",
                    "Una por agente parado, sobre su caja de texto. Su luz pasa a «te espera».",
                    Tone::Good,
                ),
                (
                    "Ventana",
                    "La abres tú. El foco se queda dentro y siempre hay una línea de seguridad.",
                    Tone::Warn,
                ),
                (
                    "Cola",
                    "«3 te esperan» en la barra de título. ⌘J salta a la más antigua.",
                    Tone::Muted,
                ),
            ],
        ),
        slide(
            "steps",
            "Una ventana va en cuatro fases",
            "",
            &[
                ("Vista previa", "qué va a cambiar", none),
                ("Confirmar", "Cancelar tiene el foco", none),
                ("Ejecutar", "una línea por paso", none),
                ("Resultado", "bien o falló, con deshacer", none),
            ],
        ),
        slide(
            "compare",
            "Tarjeta fija o ventana",
            "",
            &[
                ("Tarjeta fija", "de un agente", Tone::Good),
                ("Ventana", "de toda la app", Tone::Warn),
            ],
        ),
        slide(
            "table",
            "De dónde viene cada decisión",
            "",
            &[("guard", "preguntar o bloquear", none)],
        ),
        slide(
            "timeline",
            "Cambios propuestos en aval",
            "",
            &[("P1", "los hooks preguntan en la app", Tone::Good)],
        ),
        slide(
            "checklist",
            "Antes de publicar",
            "",
            &[("Tests", "los del protocolo pasan", Tone::Good)],
        ),
        slide(
            "closing",
            "Revisa el plan y luego ejecútalo",
            "deck hecho → ya se puede ejecutar",
            &[],
        ),
    ];
    view.decks.slides = Some(("decisions-ui".into(), Ready(Preview::Slides(slides))));
    view.decks.slide = 2;
}

/// The HubNotes board: nine notes of three kinds, three lessons, the first one open.
pub fn notes(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_notes::{Lesson, Notes, Verdict};
    let now = aval_desktop::features::app_life::updater::unix_now();
    let oldest = rfc3339(now - 41 * 86_400)[..10].to_string();
    let note = |date: &str, kind: &str, text: &str, evidence: &str| {
        (
            date.to_string(),
            kind.to_string(),
            text.to_string(),
            Some(evidence.to_string()),
        )
    };
    view.notes.list = Ready(Notes::new([
        note(
            "2026-12-07",
            "next",
            "Rehacer el deck de decisiones",
            "odd/tasks/decisions-ui.md",
        ),
        note(
            "2026-12-08",
            "next",
            "Añadir la lista de copias al hub",
            "docs/core-protocol.md",
        ),
        note(
            "2026-11-27",
            "gotcha",
            "Huecos del canvas: rutas con puntos",
            "design/Hub.dc.html",
        ),
        note(
            "2026-11-29",
            "gotcha",
            "Los tests de reintento usan reloj manual",
            "protocol/src/backoff.rs",
        ),
        note(
            "2026-12-05",
            "gotcha",
            "notes.md nunca se sube en un commit",
            ".gitignore",
        ),
        note(
            "2026-12-08",
            "gotcha",
            "Solo tu usuario puede conectar con aval",
            "protocol/src/link.rs",
        ),
        note(
            "2026-11-30",
            "decision",
            "Los scripts de internet siguen bloqueados",
            ".aval/guard.policy",
        ),
        note(
            "2026-12-03",
            "decision",
            "Un mensaje por línea entre app y aval",
            "docs/core-protocol.md",
        ),
        note(
            "2026-12-08",
            "decision",
            "El hub es una hoja, no una ventana",
            "docs/hub.md",
        ),
        note(
            &oldest,
            "next",
            "Revisar los permisos del llavero",
            "docs/hub.md",
        ),
    ]));
    let lesson = |name: &str, paths: &[&str], commands: &[&str], chars: usize| {
        Lesson {
            name: name.into(),
            paths: paths.iter().map(|p| p.to_string()).collect(),
            commands: commands.iter().map(|c| c.to_string()).collect(),
            // The board's two lines of body, padded with zero-width joiners to the size its meter shows.
            body: {
                let text = "Antes de un push, lee las reglas de la rama. Nunca hagas force-push a main; sube las etiquetas de versión de una en una.";
                let pad = chars.saturating_sub(text.chars().count());
                format!("{text}{}", "\u{2060}".repeat(pad))
            },
        }
    };
    view.notes.lessons = Ready(vec![
        lesson(
            "Antes de un push",
            &[],
            &["/git push/", "/git push.*--force/"],
            412,
        ),
        lesson(
            "Cambios en el protocolo",
            &["crates/protocol/**", "docs/core-protocol.md"],
            &[],
            688,
        ),
        lesson(
            "Deck antes de ejecutar un plan",
            &["odd/tasks/*.md"],
            &["/aval deck/"],
            530,
        ),
    ]);
    view.notes.open = Some("Antes de un push".into());
    view.notes.test_text = "git push origin main".into();
    view.notes.verdict = Some(Verdict::Fires);
    view.notes.proposed = Some(2);
    view.notes.draft = Some(aval_desktop_core::hub_notes::Draft {
        name: String::new(),
        command: ".".into(),
        body: "x".repeat(1342),
    });
}

/// The Memory board's results for "reconexión".
pub fn memory(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_memory::Hit;
    let hit = |id: &str, kind: &str, title: &str, project: &str, day: &str, content: &str| Hit {
        id: id.into(),
        project: project.into(),
        kind: kind.into(),
        title: title.into(),
        content: content.into(),
        created_at: Some(format!("{day}T10:00:00Z")),
    };
    let body = "Qué: reintenta tras 1, 2, 4 y 8 s, con tope de 30 s.\nPor qué: aval se reinicia al actualizarse; los paneles conservan lo último que mostraban.\nDónde: crates/protocol/src/link.rs".replace("\\n", "\n");
    view.memory.backend = aval_desktop::features::hub::memory::Backend::Store("engram".into());
    view.memory.query = "reconexión".into();
    view.memory.results = Ready(vec![
        hit(
            "1",
            "decision",
            "Reconectar espera cada vez más",
            "aval-desktop",
            "2026-12-07",
            &body,
        ),
        hit(
            "2",
            "bug",
            "El temporizador no se paraba",
            "aval-desktop",
            "2026-12-03",
            "x",
        ),
        hit(
            "3",
            "decision",
            "Al conectar se mira la versión",
            "aval",
            "2026-12-01",
            "x",
        ),
        hit(
            "4",
            "pattern",
            "Los tests usan un reloj manual",
            "aval-desktop",
            "2026-11-29",
            "x",
        ),
        hit(
            "5",
            "decision",
            "Los avisos vienen de aval",
            "aval",
            "2026-11-27",
            "x",
        ),
        hit(
            "6",
            "discovery",
            "Los paneles aguantan sin aval",
            "aval-desktop",
            "2026-11-25",
            "x",
        ),
    ]);
    view.memory.open = 0;
}

/// The HubSkills board, Skills tab: nine skills, the last one off.
pub fn skills(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_skills::{Skill, SkillScope::*, SkillState::*, Skills};
    let skill = |name: &str, scope, state, path: &str, tokens, calls| Skill {
        name: name.into(),
        scope,
        state,
        path: path.into(),
        tokens,
        calls,
    };
    view.skills.skills = Ready(Skills {
        window_days: 30,
        total_tokens: 1157,
        skills: vec![
            skill(
                "aval-plan-deck",
                Global,
                On,
                "~/.claude/skills/aval-plan-deck",
                200,
                41,
            ),
            skill(
                "aval-herdr",
                Global,
                On,
                "~/.claude/skills/aval-herdr",
                190,
                0,
            ),
            skill("engram:memory", Plugin, On, "", 170, 128),
            skill("aval-tdd", Global, On, "~/.claude/skills/aval-tdd", 150, 63),
            skill("aval-pr", Global, On, "~/.claude/skills/aval-pr", 130, 9),
            skill(
                "aval-work-units",
                Global,
                On,
                "~/.claude/skills/aval-work-units",
                110,
                17,
            ),
            skill(
                "accessibility",
                Project,
                On,
                ".claude/skills/accessibility",
                100,
                4,
            ),
            skill(
                "aval-skill-creator",
                Global,
                NameOnly,
                "~/.claude/skills/aval-skill-creator",
                107,
                2,
            ),
            skill("session-report", Plugin, Off, "", 90, 0),
        ],
    });
}

/// The HubSkills board, Herramientas tab.
pub fn tools(view: &mut HubView, _: &mut Context<HubView>) {
    use aval_desktop::features::hub::skills::Tab;
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_skills::{Cost, Tool, ToolScope, Tools};
    let tool = |name: &str, scope, transport: &str, enabled, cost, calls| Tool {
        name: name.into(),
        scope,
        transport: transport.into(),
        enabled,
        cost,
        calls,
    };
    let known = |tokens, tools| Cost::Known { tokens, tools };
    let none = || Cost::NoData { reason: None };
    view.skills.tab = Tab::Tools;
    view.skills.tools = Ready(Tools {
        window_days: 30,
        servers: vec![
            tool(
                "engram",
                ToolScope::User,
                "stdio",
                true,
                known(3200, 18),
                212,
            ),
            tool("github", ToolScope::User, "http", true, known(3800, 26), 9),
            tool("playwright", ToolScope::User, "stdio", true, none(), 0),
            tool(
                "context7",
                ToolScope::User,
                "http",
                true,
                known(1400, 2),
                37,
            ),
            tool("fetch", ToolScope::Project, "stdio", true, none(), 0),
            tool(
                "aval-ui",
                ToolScope::Project,
                "stdio",
                true,
                known(800, 4),
                12,
            ),
            tool(
                "sqlite",
                ToolScope::Project,
                "stdio",
                false,
                known(1200, 6),
                0,
            ),
            tool(
                "claude.ai Gmail",
                ToolScope::Connector,
                "claude.ai",
                true,
                none(),
                3,
            ),
        ],
        recommend: vec![],
    });
}

/// The HubSkills board, Herramientas tab after Comprobar costes: the two idle tools measured and
/// recommended, the connector still unmeasured.
pub fn tools_probed(view: &mut HubView, cx: &mut Context<HubView>) {
    use aval_desktop::features::hub::skills::Probe;
    use aval_desktop_core::hub::Load::Ready;
    use aval_desktop_core::hub_skills::Cost;
    tools(view, cx);
    if let Ready(tools) = &mut view.skills.tools {
        for (name, tokens, count) in [("playwright", 5000, 21), ("fetch", 600, 1)] {
            if let Some(t) = tools.servers.iter_mut().find(|t| t.name == name) {
                t.cost = Cost::Known {
                    tokens,
                    tools: count,
                };
            }
        }
        tools.recommend = vec!["playwright".into(), "fetch".into()];
    }
    view.skills.probe = Probe::Done;
}

/// The space of the board's dialogs, `~/code/aval-desktop`.
fn in_project(view: &mut HubView) {
    let home = std::env::var("HOME").unwrap_or_default();
    view.folder = Some(format!("{home}/code/aval-desktop").into());
}

/// The HubSkills board, `preview`: Desactivar playwright open over the probed Herramientas tab.
pub fn preview(view: &mut HubView, cx: &mut Context<HubView>) {
    tools_probed(view, cx);
    in_project(view);
    view.skills.pending = Some(aval_desktop_core::hub_skills::Target::Tool(
        "playwright".into(),
    ));
}

/// The HubSkills board, `preview-used`: Desactivar aval-tdd, a skill the agents used 63 times.
pub fn preview_used(view: &mut HubView, cx: &mut Context<HubView>) {
    skills(view, cx);
    in_project(view);
    view.skills.pending = Some(aval_desktop_core::hub_skills::Target::Skill(
        "aval-tdd".into(),
    ));
}

/// A view with no board to set it against: the app image goes to `target/visual/<board>/<view>.app.png`
/// so a person can look at it, and the case passes.
pub fn observe(board: &str, view: &str, app: &RgbaImage) -> Case {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/visual")
        .join(board);
    std::fs::create_dir_all(&dir).unwrap();
    app.save(dir.join(format!("{view}.app.png"))).unwrap();
    Case::Pass
}

/// The sheet of `Board`'s `view` as the app draws it: `fill` puts the page's data in.
pub fn shoot(light: bool, page: Page, fill: Fill) -> RgbaImage {
    let full = capture::shoot_tiled(1280, 820, || HubScene::new(light, page, fill));
    let (x, y, w, h) = SHEET;
    full.view(x, y, w, h).to_image()
}

/// Sets the sheet against `design/out/<board>/<view>.png` and writes the app image and the diff to
/// `target/visual/<board>/`; fails above `limit`. `masks` are rectangles of the sheet.
pub fn check(board: &str, view: &str, app: &RgbaImage, masks: &[Crop], limit: f64) -> Case {
    check_crop(board, view, app, SHEET, masks, limit)
}

/// The Memory board's results column: 242x620 at (1023, 119) of the page.
pub const MEMORY_COLUMN: Crop = (1023, 119, 242, 620);

/// `chip`'s results column as the app draws it, cropped to [`MEMORY_COLUMN`].
pub fn shoot_memory(chip: Chip) -> RgbaImage {
    let full = capture::shoot_tiled(1280, 820, || MemoryScene::new(chip));
    let (x, y, w, h) = MEMORY_COLUMN;
    full.view(x, y, w, h).to_image()
}

/// [`check`] for an app image cropped to `crop` of the board's page.
pub fn check_crop(
    board: &str,
    view: &str,
    app: &RgbaImage,
    crop: Crop,
    masks: &[Crop],
    limit: f64,
) -> Case {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reference = root.join(format!("design/out/{board}/{view}.png"));
    if !reference.is_file() {
        return Case::Skip(format!(
            "no reference {}: run node design/tools/shoot.mjs {board}",
            reference.display()
        ));
    }
    let board_png = image::open(&reference).unwrap().into_rgba8();
    let (x, y, w, h) = crop;
    let sheet = board_png.view(x, y, w, h).to_image();
    let diff = compare_masked(&sheet, app, masks).unwrap();
    let dir = root.join("target/visual").join(board);
    std::fs::create_dir_all(&dir).unwrap();
    app.save(dir.join(format!("{view}.app.png"))).unwrap();
    diff.image
        .save(dir.join(format!("{view}.diff.png")))
        .unwrap();
    let ratio = diff.ratio();
    println!(
        "  {board}/{view}: {:.2}% differ (limit {:.1}%)",
        ratio * 100.0,
        limit * 100.0
    );
    assert!(
        ratio <= limit,
        "{board}/{view}: {:.2}% of pixels differ (limit {:.1}%); see {}",
        ratio * 100.0,
        limit * 100.0,
        dir.display()
    );
    Case::Pass
}
