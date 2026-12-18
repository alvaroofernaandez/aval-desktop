//! Client of `aval acp -- <agent>`, the ACP proxy (issue #39).
//!
//! Every wire shape is marked as aval's `docs/acp-conversation.md` marks it:
//! tested, observed or hypothesis. What is a hypothesis lives in
//! `hypothesis.rs`, so a real capture changes one file.

pub mod client;
pub mod files;
pub mod host;
pub mod hypothesis;
pub mod messages;
pub mod socket_terminals;
pub mod terminals;
