//! The copy of the quit and close-pane dialogs, as `Content` for the host.

use aval_desktop_core::app_life::{Summary, quit_lines};
use aval_desktop_core::dialogs::{Button, Phase, Request, Role};
use aval_desktop_core::i18n::{t, t_with};

use crate::assets::Icon;
use crate::features::dialogs::view::{Content, Safety};

/// The quit dialog: what keeps running, Cancel first.
pub fn quit(summary: &Summary) -> Content {
    Content {
        icon: Icon::TriangleAlert,
        title: t("app_life.quit.title"),
        subtitle: t("app_life.quit.body"),
        origin: None,
        does: quit_lines(summary),
        data: Vec::new(),
        safety: Safety::Undoable(t("app_life.quit.safe")),
        labels: vec![t("app_life.quit.cancel"), t("app_life.quit.confirm")],
    }
}

/// The quit dialog when core did not say what runs: it says so instead of a
/// list. Quitting stops nothing, so confirming is safe.
pub fn quit_unknown() -> Content {
    Content {
        does: vec![t("app_life.quit.unknown")],
        ..quit(&Summary::default())
    }
}

/// The restart variant when core did not say what runs.
pub fn restart_unknown(version: &str) -> Content {
    Content {
        does: vec![t("app_life.quit.unknown")],
        ..restart(&Summary::default(), version)
    }
}

/// The restart-to-update variant of the quit dialog for `version`.
pub fn restart(summary: &Summary, version: &str) -> Content {
    Content {
        icon: Icon::TriangleAlert,
        title: t("app_life.restart.title"),
        subtitle: t_with("app_life.restart.body", &[("version", version)]),
        origin: None,
        does: quit_lines(summary),
        data: Vec::new(),
        safety: Safety::Undoable(t("app_life.restart.safe")),
        labels: vec![t("app_life.quit.cancel"), t("app_life.restart.confirm")],
    }
}

/// Closing the working pane of `agent`.
pub fn close_pane(agent: &str) -> Content {
    let named = [("agent", agent)];
    Content {
        icon: Icon::TriangleAlert,
        title: t_with("app_life.close.title", &named),
        subtitle: t_with("app_life.close.body", &named),
        origin: None,
        does: Vec::new(),
        data: Vec::new(),
        safety: Safety::Undoable(t("app_life.close.saved")),
        labels: vec![t("app_life.quit.cancel"), t("app_life.close.confirm")],
    }
}

/// The card of a pane whose folder is gone: retry, a new conversation in the
/// workspace, or close it. Closing is Cancel, so Esc does it.
pub fn folder_request(opener: &str) -> Request {
    let button = |id: &str, role| Button {
        id: id.into(),
        role,
    };
    Request {
        id: "folder-missing".into(),
        destructive: false,
        fields: 0,
        buttons: vec![
            button("close", Role::Cancel),
            button("new", Role::Secondary),
            button("retry", Role::Primary),
        ],
        opener: opener.into(),
        phase: Phase::Confirm,
    }
}

/// The folder card for `path`.
pub fn folder(path: &str) -> Content {
    Content {
        icon: Icon::TriangleAlert,
        title: t("app_life.folder.missing"),
        subtitle: t("app_life.folder.hint"),
        origin: None,
        does: vec![path.to_string()],
        data: Vec::new(),
        safety: Safety::Undoable(t("app_life.closed.saved")),
        labels: vec![
            t("app_life.folder.close"),
            t("app_life.folder.new"),
            t("app_life.folder.retry"),
        ],
    }
}
