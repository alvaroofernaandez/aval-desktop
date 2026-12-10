# Plan: Rust workspace, toolchain pin and CI (#30)

Status: done (PR #56). Branch `chore/rust-workspace` from `main`.

## Goal

Create the workspace every later issue builds on: three crates, the toolchain
pin from ADR 0003, and CI jobs `check` (macOS) and `linux`.

## Inputs

- Issue #30.
- [ADR 0003](../../docs/adr/0003-gpui-pin-and-terminal-from-spike.md): Rust
  1.100.0, edition 2024, `resolver = "3"`, and `gpui-pre =0.3.16`.
- [docs/build.md](../../docs/build.md): the workspace table and the packages
  table.

## Tasks (one commit each)

1. **Workspace and crates.** Do these in RED, then GREEN order:
   - RED: one smoke test per crate (`crates/*/tests/smoke.rs`), each
     asserting the crate's `NAME` constant. They fail because the crates have
     no skeleton yet.
   - GREEN: the root virtual `Cargo.toml`, with `members` set to the three
     crates and `exclude = ["spike"]`; the skeletons; `Cargo.lock`.
   - `app` depends on `gpui` and `gpui_platform` through
     `[workspace.dependencies]`, pinned as ADR 0003 says. Its `main` opens
     nothing yet.
2. **CI.** Add `.github/workflows/rust.yml`:
   - job `check` on macos-latest runs fmt, clippy `-D warnings` and test;
   - job `linux` on ubuntu-latest installs the apt list from docs/build.md,
     then builds and tests;
   - read-only token; actions pinned by SHA.

   Add the `cargo` ecosystem to `.github/dependabot.yml`.
3. **Docs.** In docs/build.md:
   - add the `serde_json` row, with the version taken from the lock;
   - rewrite the Linux packages line with what the `linux` job needed.

## Result

- `cargo test --workspace` on macOS: 3 passed, 0 failed. fmt and clippy
  `-D warnings`: exit 0.
- CI on #56: `check` passed (4m20s cold, 1m0s cached); `linux` passed. A cold
  run with no cache, the trimmed list
  `libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev`,
  built and passed the tests.
- Not run: opening a window on Linux; nothing builds `gpui-kit` yet.

## Risks

- GPUI on Linux may need packages beyond the list, or the `wayland`/`x11`
  features. The `linux` job's first run settles it. A failure there is
  recorded, not hidden.
- `runtime_shaders` compiles shaders at startup on macOS CI. That is
  acceptable, because no test renders yet.

## Out of scope

- Feature code, the conformance job (#31), bench and visual CI (#33, #34),
  packaging (#38) and Windows.
