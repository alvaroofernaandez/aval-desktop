//! The words of step 1 against the Onboarding and CoreStates boards and `design/copy.md`.

use aval_desktop::features::onboarding::view::{failure_text, status_text, value_text};
use aval_desktop_core::onboarding::{Failure, Responds, Source, Status, Value};

/// Onboarding board, `CH`: the version row shows `aval 0.12.0`.
#[test]
fn the_version_row_reads_aval_and_the_number() {
    assert_eq!(value_text(&Value::Version("0.12.0".into())), "aval 0.12.0");
    assert_eq!(value_text(&Value::Yes), "Sí");
    assert_eq!(
        value_text(&Value::Responds(Responds::Instant)),
        "Al instante"
    );
    assert_eq!(value_text(&Value::Responds(Responds::Ms(740))), "740 ms");
    assert_eq!(
        value_text(&Value::Installed {
            source: Source::Homebrew,
            path: "/opt/homebrew/bin/aval".into()
        }),
        "Homebrew · /opt/homebrew/bin/aval"
    );
}

/// copy.md: "Can't reach aval" is "No se puede conectar con aval"; CoreStates: "aval necesita
/// actualizarse". The other three lines are in no board (the undrawn D12 state).
#[test]
fn a_failing_row_speaks_the_board_words_where_there_are_some() {
    assert_eq!(
        failure_text(&Failure::Unreachable),
        "No se puede conectar con aval."
    );
    assert_eq!(failure_text(&Failure::TooOld), "aval necesita actualizarse");
    assert_eq!(
        failure_text(&Failure::NotFound),
        "No encontramos aval en tu equipo."
    );
}

/// Onboarding board, `link`: Buscando / Comprobando / Conectado a aval.
#[test]
fn the_status_line_has_the_boards_three_texts() {
    assert_eq!(status_text(Status::Searching), "Buscando aval…");
    assert_eq!(status_text(Status::Checking), "Comprobando aval…");
    assert_eq!(status_text(Status::Connected), "Conectado a aval.");
    assert_eq!(status_text(Status::Failed), "");
}
