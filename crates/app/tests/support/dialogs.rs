//! The Modals board's anatomy dialog: destructive, with every part.

use aval_desktop::assets::Icon;
use aval_desktop::features::dialogs::view::{Content, Safety};
use aval_desktop_core::dialogs::{Button, Phase, Request, Role};

pub fn anatomy_request() -> Request {
    Request {
        id: "anatomy".into(),
        destructive: true,
        fields: 0,
        buttons: vec![
            Button {
                id: "cancel".into(),
                role: Role::Cancel,
            },
            Button {
                id: "go".into(),
                role: Role::Primary,
            },
        ],
        opener: "row".into(),
        phase: Phase::Confirm,
    }
}

/// The board's sample copy; a real dialog takes its copy through `t(key)`.
pub fn anatomy() -> Content {
    let row = |k: &str, v: &str| (k.to_string(), v.to_string());
    Content {
        icon: Icon::Trash2,
        title: "¿Eliminar la copia decisions-ui?".into(),
        subtitle: "Una copia aparte del proyecto.".into(),
        origin: Some("Tareas".into()),
        does: vec![
            "$ aval task rm decisions-ui".into(),
            "# borra .worktrees/decisions-ui".into(),
        ],
        data: vec![
            row("Rama", "task/decisions-ui"),
            row("Carpeta", ".worktrees/decisions-ui"),
            row("Commits nuevos", "3"),
        ],
        safety: Safety::Undoable(
            "Tu rama task/decisions-ui y sus commits se quedan. Solo se borra esta carpeta.".into(),
        ),
        labels: vec!["Cancelar".into(), "Eliminar la copia".into()],
    }
}
