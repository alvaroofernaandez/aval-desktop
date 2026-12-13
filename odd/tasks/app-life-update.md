# App life: the real update (#37 update part, #38 packaging gaps)

Issues #37 and #38. Board: `design/canvas/AppLife.dc.html`. Builds on
`odd/tasks/app-life.md`, whose PR 06 left a stub feed.

## Goal

The update pill leaves Idle when a newer GitHub release exists. "Actualizar
ahora" downloads the archive, checks it against `SHA256SUMS` and replaces the
app bundle only after the check passes. "Omitir esta versión" survives a
restart. A smoke script proves the built bundle launches.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Shell out to `curl` (preinstalled on macOS) | No crate of the workspace does HTTP; a TLS client (`ureq`, `reqwest`) is a heavy new dependency tree for two GETs | Adding an HTTP crate |
| Repo slug from `[workspace.package] repository` (`env!("CARGO_PKG_REPOSITORY")`) | One place, no git at run time | Reading `git remote` in the app |
| Latest version from `GET /repos/<slug>/releases/latest`; archive and sums URLs derived from the tag (`releases/download/v<ver>/<asset>`) | `latest` skips drafts and prereleases; asset names are fixed by release.yml | Parsing the asset list |
| Parsing, asset names, HTTP status mapping and bundle-path rules are pure, in `core/src/update.rs` | Core stays I/O-free and testable | Logic in the view |
| Download streams curl's stdout through `sha2` in Rust | The hash is computed by us, progress is bytes over the release asset size | `shasum` shell-out |
| Install = extract next to the running bundle, `codesign --verify`, rename old aside, rename new in, delete old; roll back on error | Same volume makes both renames atomic; the verified bundle never half-exists | Copying over the bundle |
| Not inside a `.app` or under `/AppTranslocation/` is a failure card, nothing is touched | The board's two cards | Guessing a path |
| An inert `Updater` is the default; only `window.rs` switches the live feed on | Tests and `cargo run` never reach the internet | A feature flag |
| Skip, last check and latest version are stored in `state.json` (`State` has `skipped_version` and `last_check`; adds `latest_version`) | Fields exist; the 6 h cache needs the last result to show the pill after a restart | A new file |
| The terminal missing-folder notice is documented, not built | See Result: no path opens a plain terminal in a remembered folder | A notice nothing triggers |

## Tasks

1. RED `crates/core/tests/update.rs`: `parses_the_latest_release`,
   `http_status_maps_to_a_failure`, `asset_names_follow_the_release_workflow`,
   `bundle_root_rejects_translocation_and_loose_binaries`; and
   `crates/core/tests/settings.rs`: `latest_version_round_trips`. Then the pure
   functions. Commit `feat(core): release parsing and bundle rules for updates`.
2. RED `crates/app/tests/update_feed.rs`: against a local fake HTTP server the
   check returns the version, maps 403 to `RateLimited`, a refused connection to
   `Offline`, a slow server to `Check`. Then `feed.rs` over `curl`.
   Commit `feat(app): check GitHub releases for a newer version`.
3. RED `crates/app/tests/update_install.rs`: with a fake server serving a real
   `tar.gz` and `SHA256SUMS`, a good download installs (bundle replaced, no
   leftovers); a bad sum yields `ChecksumMismatch` and the bundle is untouched;
   a read-only folder yields `CannotReplace` and the bundle is untouched. Then
   `download.rs`. Commit `feat(app): download, verify and install an update`.
4. RED `crates/app/tests/update_state.rs` (skip persists and survives a reload,
   a fresh cache shows the saved version without a request) and the frame test
   in `tests/host.rs` for the wiring. Then `remember.rs` and the minimal
   `frame.rs`/`window.rs` edits. Commit `feat(app): remember the skipped version and the last check`.
5. Visual case `app_life_close_dialog_*` against the AppLife board
   (`design/out/AppLife/{dark,light}.png`). Calibrated ratio goes in docs/build.md.
   Commit `test(app): AppLife visual case`.
6. `scripts/smoke-bundle.sh` and a step in the `bundle` job. No test: a script
   whose check is running it (done locally on a built bundle). Commit
   `ci: smoke-test the macOS bundle`.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `node design/tools/shoot.mjs AppLife` then
`cargo test -p aval-desktop --test visual`, `scripts/check-docs.sh`,
`scripts/bundle-macos.sh` then `scripts/smoke-bundle.sh`.

## Result

Done on `feat/app-life-update` (#37 update part, #38 packaging gaps).

- Update check, download, SHA256 verify and install are real (`feed.rs`,
  `download.rs`, `updater.rs`). HTTP goes through `curl` (no HTTP crate in the
  workspace); the hash is computed in Rust. The stub `check` is gone.
- Skipped version, last check and latest version persist in `state.json`.
- `AppLife` visual case compares the title-bar button in three states, dark and
  light (`PILL_DIFF_RATIO` 15%, measured 10-13%), plus a wrong-state negative.
- `scripts/smoke-bundle.sh` runs in the `bundle` CI job.

Not done, with the reason:

- Dialog comparison against the AppLife board: `DialogView` is 520 px, the board
  draws 440 and 560 px dialogs, so no crop matches.
- Item 4 (missing-folder notice for a plain terminal): not reachable. Split and
  new-tab inherit the cwd of a live pane reported by core, so no path opens a
  plain terminal in a remembered folder; the notice surface is in `frame.rs`,
  which another agent is editing. `resolve_folder(.., Kind::Terminal)` in core
  is ready and tested.
- Unverified: a real update against a real release, signing and notarisation,
  `codesign --verify` on a Developer-ID-signed bundle.

