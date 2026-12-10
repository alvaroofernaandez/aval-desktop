//! Where the update machine's first event comes from. Issue #37 names no feed
//! URL or asset names (#38 owns them), so this is a stub: no network, no
//! download, no install. A real check replaces `check` and feeds the same
//! `Checked` event.

use aval_desktop_core::update::Failure;

/// The latest published version, or why it could not be read. The stub says
/// the running version is the latest.
pub fn check(current: &str) -> Result<String, Failure> {
    Ok(current.to_string())
}
