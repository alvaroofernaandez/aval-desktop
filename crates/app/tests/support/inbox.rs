//! The Inbox board's open bell menu: three unread rows, then two read ones.

use aval_desktop_core::inbox::{Inbox, Kind, MenuView};

/// The board's list, at `NOW`: a push to wait on, a failed test run, a
/// question asked three times, a finished agent and the reconnect.
pub fn board_menu() -> MenuView {
    const NOW: u64 = 10_000;
    let mut inbox = Inbox::default();
    inbox.connected(4, 9, NOW - 3600);
    inbox.raise(
        "t4",
        Kind::Done,
        "aval",
        Some("9 archivos listos para revisar · review".into()),
        NOW - 840,
    );
    let site = Some("Pregunta qué diseño usar · main, panel 1".to_string());
    inbox.raise("t3", Kind::Blocked, "site", site.clone(), NOW - 1000);
    inbox.mark_all_read();
    inbox.raise("t3", Kind::Blocked, "site", site.clone(), NOW - 900);
    inbox.mark_all_read();
    inbox.raise("t3", Kind::Blocked, "site", site, NOW - 360);
    inbox.raise(
        "t2",
        Kind::Error,
        "aval-desktop",
        Some("cargo test falló · spike, panel 1".into()),
        NOW - 120,
    );
    inbox.raise(
        "t1",
        Kind::Blocked,
        "aval",
        Some("Quiere ejecutar git push · main, panel 2".into()),
        NOW,
    );
    inbox.view(NOW)
}
