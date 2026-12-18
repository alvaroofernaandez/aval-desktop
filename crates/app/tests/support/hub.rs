//! The hub pages of the aval hub boards (HubGuard, HubSecrets, ...): each page is drawn with fixed
//! fixture data, never a live core, shot in dark and light and set against the board's sheet.
//! The app image and the diff are written under `target/visual/<Board>/` on every run, so a person
//! can open them next to the board; the test fails only when a page drifts past its limit.

use std::path::Path;

use aval_desktop::features::hub::overview::Overview;
use aval_desktop::features::hub::reads::{Reads, Update};
use aval_desktop::features::hub::shell::HubView;
use aval_desktop_core::hub::Page;
use aval_desktop_core::hub_guard::{Last, Layer, Level, Policy, Row};
use aval_desktop_core::hub_run::Outcome;
use aval_desktop_core::hub_secrets::{Entry, Secrets, State};
use aval_desktop_core::settings::Theme;
use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*};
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
        guard: std::sync::Arc::new(|| Ok(None)),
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
}

/// The HubSecrets board's table.
pub fn secrets(view: &mut HubView, _: &mut Context<HubView>) {
    let entry = |name: &str, state| Entry {
        name: name.into(),
        state,
        reason: None,
    };
    view.secrets = aval_desktop_core::hub::Load::Ready(Secrets::new(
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
    ));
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let reference = root.join(format!("design/out/{board}/{view}.png"));
    if !reference.is_file() {
        return Case::Skip(format!(
            "no reference {}: run node design/tools/shoot.mjs {board}",
            reference.display()
        ));
    }
    let board_png = image::open(&reference).unwrap().into_rgba8();
    let (x, y, w, h) = SHEET;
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
