//! Client of aval core over its unix socket (ADR 0002).

pub mod framing;
pub mod path;

pub const NAME: &str = env!("CARGO_PKG_NAME");
