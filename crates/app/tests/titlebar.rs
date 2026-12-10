use std::time::Duration;

use aval_desktop::assets::Icon;
use aval_desktop::features::workspace::titlebar::{Space, Tab, TitleBarModel, Tone, chip};
use aval_desktop_protocol::link::LinkState;

#[test]
fn a_ready_link_has_no_chip() {
    assert_eq!(chip(&LinkState::Ready), None);
}

#[test]
fn every_other_state_has_its_glyph_tone_and_text() {
    let cases = [
        (
            LinkState::Connecting,
            "…",
            Tone::Muted,
            "Conectando con aval",
        ),
        (
            LinkState::Reconnecting {
                retry_in: Duration::from_secs(4),
            },
            "!",
            Tone::Warn,
            "Reconectando en 4 s",
        ),
        (
            LinkState::Mismatch,
            "×",
            Tone::Fail,
            "aval necesita actualizarse",
        ),
        (
            LinkState::Unresponsive,
            "×",
            Tone::Fail,
            "No se puede conectar con aval",
        ),
    ];
    for (link, glyph, tone, text) in cases {
        assert_eq!(
            chip(&link),
            Some((glyph, tone, text.to_string())),
            "{link:?}"
        );
    }
}

#[test]
fn the_model_takes_its_chip_from_the_link_and_leaves_later_data_empty() {
    let tab = |title: &str| Tab {
        title: title.to_string(),
        icon: Icon::SquareTerminal,
        needs_you: false,
    };
    let space = Space {
        name: "aval".to_string(),
        needs_you: true,
    };
    let model = TitleBarModel::new(
        &LinkState::Connecting,
        space,
        vec![tab("main"), tab("x")],
        1,
    );
    assert_eq!(model.chip.map(|c| c.0), Some("…"));
    assert_eq!((model.bell, model.decisions), (0, 0));
    assert_eq!((model.tabs.len(), model.active), (2, 1));
    assert_eq!(model.space.name, "aval");
}

#[test]
fn the_update_button_has_three_looks_and_none_when_idle() {
    use aval_desktop::features::workspace::titlebar::{UpdateLook, UpdatePill, update_pill};
    use aval_desktop_core::update::{Failure, Update};
    let pill = |label: &str, tip: &str, look| {
        Some(UpdatePill {
            label: label.to_string(),
            tip: tip.to_string(),
            look,
        })
    };
    assert_eq!(update_pill(&Update::Idle), None);
    assert_eq!(update_pill(&Update::Failed(Failure::Offline)), None);
    assert_eq!(
        update_pill(&Update::Available("0.6.0".into())),
        pill(
            "Actualizar",
            "Versión 0.6.0 disponible",
            UpdateLook::Available
        )
    );
    let downloading = Update::Downloading {
        version: "0.6.0".into(),
        percent: 62,
    };
    assert_eq!(
        update_pill(&downloading),
        pill(
            "Actualizando… 62 %",
            "Instalando la versión 0.6.0",
            UpdateLook::Progress(62)
        )
    );
    assert_eq!(
        update_pill(&Update::Ready("0.6.0".into())),
        pill(
            "Reiniciar para actualizar",
            "Versión 0.6.0 instalada",
            UpdateLook::Restart
        )
    );
}
