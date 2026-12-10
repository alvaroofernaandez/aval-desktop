//! Ajustes > App says what the update machine says, with the board's copy.

use aval_desktop::features::settings::sections::{Control, Section, UpdateAction, app_rows, rows};
use aval_desktop_core::update::{Failure, Update};

/// Title, hint and the button labels of each row.
fn shown(update: &Update, skipped: Option<&str>) -> Vec<(String, String, Vec<String>)> {
    app_rows("0.5.2", update, skipped)
        .into_iter()
        .map(|r| {
            let labels = match r.control {
                Control::Actions(a) => a.into_iter().map(|(_, l)| l).collect(),
                Control::Percent(p) => vec![format!("{p} %")],
                _ => Vec::new(),
            };
            (r.title, r.hint, labels)
        })
        .collect()
}

fn one(title: &str, hint: &str, labels: &[&str]) -> Vec<(String, String, Vec<String>)> {
    vec![(
        title.to_string(),
        hint.to_string(),
        labels.iter().map(|l| l.to_string()).collect(),
    )]
}

#[test]
fn up_to_date_says_so_and_offers_a_check() {
    assert_eq!(
        shown(&Update::Idle, None),
        one(
            "Tienes la última versión",
            "versión 0.5.2",
            &["Buscar actualizaciones"]
        )
    );
}

#[test]
fn a_skipped_version_says_how_to_see_it_again() {
    assert_eq!(
        shown(&Update::Idle, Some("0.6.0")),
        one(
            "Has omitido la 0.6.0",
            "No volverá a avisarte de esta versión. Pulsa Buscar actualizaciones para verla otra vez.",
            &["Buscar actualizaciones"]
        )
    );
}

#[test]
fn an_available_version_waits_for_the_click() {
    assert_eq!(
        shown(&Update::Available("0.6.0".into()), None),
        one(
            "Hay una versión nueva: 0.6.0",
            "Se descarga, se comprueba y se instala. No cambia nada hasta que hagas clic.",
            &["Actualizar ahora", "Omitir esta versión"]
        )
    );
    let actions = match &app_rows("0.5.2", &Update::Available("0.6.0".into()), None)[0].control {
        Control::Actions(a) => a.iter().map(|(a, _)| *a).collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    };
    assert_eq!(actions, [UpdateAction::Start, UpdateAction::Skip]);
}

#[test]
fn a_download_shows_its_progress_and_keeps_the_old_version_safe() {
    let update = Update::Downloading {
        version: "0.6.0".into(),
        percent: 38,
    };
    assert_eq!(
        shown(&update, None),
        one(
            "Descargando la 0.6.0",
            "Si sales ahora, sigues con la versión 0.5.2.",
            &["38 %"]
        )
    );
}

#[test]
fn an_installed_version_offers_the_restart() {
    assert_eq!(
        shown(&Update::Ready("0.6.0".into()), None),
        one(
            "0.6.0 lista",
            "Reinicia para usarla. Tus espacios de trabajo se guardan y vuelven como los dejaste.",
            &["Reiniciar ahora"]
        )
    );
}

#[test]
fn each_failure_has_its_card_and_a_way_out() {
    let failed = |f| shown(&Update::Failed(f), None);
    assert_eq!(
        failed(Failure::Offline),
        one(
            "No se pudo buscar actualizaciones",
            "Sin conexión",
            &["Reintentar"]
        )
    );
    assert_eq!(
        failed(Failure::RateLimited),
        one(
            "No se pudo buscar actualizaciones",
            "Demasiadas comprobaciones por ahora. Vuelve a intentarlo en una hora.",
            &["Reintentar"]
        )
    );
    assert_eq!(
        failed(Failure::Translocated),
        one("No se puede actualizar desde aquí", "", &[])
    );
    assert_eq!(
        failed(Failure::CannotReplace),
        one("No se puede sustituir la app", "", &[])
    );
    assert_eq!(
        failed(Failure::ChecksumMismatch),
        one("La descarga no coincide", "", &["Reintentar"])
    );
}

#[test]
fn the_section_is_in_the_nav_and_search_sees_the_idle_rows() {
    assert_eq!(Section::ALL.last(), Some(&Section::App));
    assert_eq!(Section::App.title(), "App");
    assert_eq!(rows(Section::App, &Default::default()).len(), 1);
}
