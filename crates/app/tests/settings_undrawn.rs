//! Teclado and Conexión, which no board draws (issue #32, D12).

use std::time::Duration;

use aval_desktop::features::settings::sections::{Control, Section, rows, status};
use aval_desktop_core::settings::Settings;
use aval_desktop_protocol::link::LinkState;

fn titles(section: Section, s: &Settings) -> Vec<String> {
    rows(section, s).into_iter().map(|r| r.title).collect()
}

#[test]
fn keyboard_has_the_keymap_file_and_its_button() {
    let rows = rows(Section::Keyboard, &Settings::default());
    assert_eq!(
        titles(Section::Keyboard, &Settings::default()),
        ["Atajos de teclado"]
    );
    assert_eq!(
        rows[0].control,
        Control::OpenFile {
            label: "Abrir archivo".to_string()
        }
    );
}

#[test]
fn connection_has_status_address_and_the_aval_path_field() {
    let mut s = Settings::default();
    s.core.aval_path = "/opt/aval/bin/aval".to_string();
    assert_eq!(
        titles(Section::Connection, &s),
        ["Estado", "Dirección de aval", "Programa aval"]
    );
    let field = &rows(Section::Connection, &s)[2];
    assert_eq!(
        field.control,
        Control::Field {
            value: "/opt/aval/bin/aval".to_string()
        }
    );
}

#[test]
fn status_says_the_core_states_copy() {
    assert_eq!(status(&LinkState::Ready), "√ Conectado a aval");
    assert_eq!(status(&LinkState::Connecting), "Conectando con aval");
    assert_eq!(
        status(&LinkState::Reconnecting {
            retry_in: Duration::from_secs(4)
        }),
        "Reconectando en 4 s"
    );
    assert_eq!(status(&LinkState::Mismatch), "aval está desactualizado");
    assert_eq!(
        status(&LinkState::Unresponsive),
        "No se puede conectar con aval"
    );
}
