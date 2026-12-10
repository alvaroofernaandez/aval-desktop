# Architecture decision records

One decision per file, `NNNN-kebab-case.md`, numbered from 0001. Sections:
Context, Decision, Rejected alternatives, Consequences, and an optional
Amendments section with dated entries. An accepted ADR is never rewritten.

The first record adopts the GUI toolchain aval chose and fixes the crate
layout. Decisions that bind this app and
core together live in aval: see its
[ADR 0008](https://github.com/alvaroofernaandez/aval/blob/main/docs/adr/0008-process-boundary-core-memory-desktop.md).

## Index

| ADR | Status | Decision |
| --- | --- | --- |
| [0001](0001-gpui-app-in-three-crates.md) | Accepted (2026-12-08), amended by 0002 | Rust and GPUI, in three crates: `core`, `protocol` and `app`. |
| [0002](0002-core-over-its-unix-socket.md) | Accepted (2026-12-08) | Talk to core over its unix socket with JSON lines, protocol `1`; start core if it is not running and never stop it. |
| [0003](0003-gpui-pin-and-terminal-from-spike.md) | Proposed (2026-12-10) | Go: pin `gpui-pre` 0.3.16 on Rust 1.100.0 with `alacritty_terminal` 0.26.0; spike #3 measured p95 key-to-paint 6.7 ms. |
