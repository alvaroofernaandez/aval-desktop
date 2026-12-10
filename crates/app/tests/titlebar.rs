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
