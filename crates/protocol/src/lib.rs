//! Client of aval core over its unix socket (ADR 0002).

pub mod acp;
pub mod aval_version;
pub mod client;
pub mod errors;
pub mod events;
pub mod fake;
pub mod framing;
pub mod history_cli;
pub mod link;
pub mod notify;
pub mod path;
pub mod runs;
pub mod spawn;
pub mod stream;
pub mod types;
pub mod usage_cli;

pub const NAME: &str = env!("CARGO_PKG_NAME");
