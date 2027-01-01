//! The History board's conversations, and the picker opened on one of its scenes.

use std::sync::Arc;

use aval_desktop::features::history::picker::PickerView;
use aval_desktop_core::history::{Record, Store};
use aval_desktop_core::settings::Theme;
use gpui::Context;

/// 2026-12-07 12:00 UTC: the board's "hace 12 min", "ayer, 18:40" and "5 dic" read from here.
const NOW: i64 = 1_796_644_800;
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// 18:40 and 11:02 of the day before.
const YESTERDAY_1840: i64 = NOW - 17 * HOUR - 20 * MINUTE;
const YESTERDAY_1102: i64 = NOW - DAY - 58 * MINUTE;

fn record(agent: &str, project: &str, title: &str, answer: &str, last: i64, turns: u32) -> Record {
    Record {
        id: title.into(),
        agent: agent.into(),
        project: format!("/w/{project}"),
        title: title.into(),
        answer: answer.into(),
        turns: Some(turns),
        last,
        ..Record::default()
    }
}

/// The seven rows drawn, then older ones up to the board's 214.
#[rustfmt::skip]
fn listed() -> Vec<Record> {
    let here = "aval-desktop";
    let mut all = vec![
        record("claude", here, "Reconectar con aval tras la suspensión", "Listo. Reintenta hasta 30 s y luego te avisa; pasan 14 tests.", NOW - 12 * MINUTE, 14),
        record("claude", here, "Chips sobre el cuadro de mensaje", "El chip Cambios ya se actualiza cuando el agente termina.", NOW - 2 * HOUR, 9),
        record("codex", here, "Revisar cómo se guarda la clave", "Dos hallazgos: la clave guardada la puede leer cualquier usuario, y…", YESTERDAY_1840, 6),
        record("claude", here, "Planificar el deck de lanzamiento", "El deck se genera; a la diapositiva 4 le falta maquetar.", NOW - 2 * DAY, 21),
        record("claude", "aval", "Resúmenes de relay más cortos", "Los resúmenes ocupan ahora una cuarta parte.", NOW - 3 * DAY, 32),
        record("opencode", "gentle-site", "Pasar el blog a Astro", "41 entradas movidas; ahora toca el feed RSS.", NOW - 13 * DAY, 11),
        record("gemini", "notes-app", "Esbozar cómo se sincronizan las notas", "Tres tablas y un registro de cambios; borrador en docs/.", NOW - 20 * DAY, 7),
    ];
    all.extend((all.len()..214).map(|n| {
        record("claude", "aval", &format!("Anterior {n}"), "", NOW - 30 * DAY - n as i64, 3)
    }));
    all
}

/// What "eror acces" finds.
#[rustfmt::skip]
fn found() -> Vec<Record> {
    let asked = |r: Record, prompt: &str| Record { prompt: prompt.into(), ..r };
    vec![
        asked(record("claude", "aval-desktop", "Arreglar el fallo al volver de la suspensión", "", YESTERDAY_1102, 8), "el error de acceso vuelve tras suspender el equipo"),
        asked(record("claude", "aval", "Fallo al entrar en el hub", "", NOW - 3 * DAY, 32), "el hub da error de acceso tras actualizar"),
        asked(record("opencode", "gentle-site", "Texto de la página de acceso", "", NOW - 13 * DAY, 4), "escribe la página de error de acceso del blog"),
    ]
}

/// The picker as `scene` of the board draws it: list, search, rename, delete or empty.
pub fn board_picker(scene: &str, light: bool, cx: &mut Context<PickerView>) -> PickerView {
    let records = if scene == "search" { found() } else { listed() };
    let (second, third) = (records[1].clone(), records[2].clone());
    let store = Store {
        records,
        ..Store::default()
    };
    let theme = if light { Theme::Light } else { Theme::Dark };
    let core = Arc::new(|_: &str, _: Option<&str>| Ok(None));
    let mut view = PickerView::new(store, core, "/w/aval-desktop", (NOW, 0), theme, cx);
    match scene {
        "search" => {
            view.state.query = "eror acces".into();
            view.state.selected = 2;
        }
        "empty" => view.state.query = "kanban arrastrar".into(),
        "rename" => {
            view.state.selected = 1;
            view.state.start_rename(&second);
        }
        _ => view.hover_row(2, true, cx),
    }
    if scene == "delete" {
        view.state.ask_delete(&third);
    }
    view
}
