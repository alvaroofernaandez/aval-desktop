# First-run welcome and setup (#24)

Issue #24. There is no first-run screen: a new user lands in an empty window
and cannot tell whether aval is installed, current or reachable. This plan
adds the three-step welcome of `Onboarding.dc.html`, with real checks, in
three chained PRs. It reuses the dot field and the shared clock of #25.

## Goal

On the first launch (`onboarding.seen = false`) a panel checks aval for real,
lets the person pick theme and keys, and opens a first space from a project
folder. It can be skipped at any step and reopened from the palette. With
reduced motion there is no intro and no tour.

## Facts read before planning

- `protocol::spawn::{login_env, find_aval}` find the binary;
  `Connection::open` + `Hello` do the handshake; a `version` error means
  "aval necesita actualizarse" (core-contract section 5).
- `aval --version` on this machine prints
  `aval dev (darwin/arm64)` then `commit:`, `built:`, `channel:` lines: a dev
  build has no semver. The issue's `aval version` output is unverified, so the
  reader takes the first semver in the text and treats a dev build as current.
- `Settings` has `onboarding.seen` and `core.aval_path`; it has no `keys`
  table yet, so `keys.style` is added here with its row in `docs/build.md`.
- A space has no root folder in the protocol (`workspace.new` takes `{id?,
  name}`); `tab.new` carries `cwd`. The existing flow is `Cmd::NewSpace` then
  `Cmd::NewTab` (`frame/actions.rs`).
- Sibling agents edit `keys.rs`, `frame.rs` and `frame/actions.rs`; my code
  goes in new modules and I touch only my own lines in shared files.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure logic in `core/src/onboarding.rs`: step model, check results, scan ranking, version rule | testable without a window | Logic inside views |
| The `aval version` reader is one protocol module with saved samples | the format is unpinned; one place to fix | Parsing in the view |
| A dev build with no semver passes the version check | the installed build is a dev build | Failing every dev build |
| "Abrir espacio" runs `NewSpace` (folder name) then `NewTab` (cwd = folder) from the onboarding module | a space has no folder; avoids edits in `actions.rs` | Changing the shared `settled` path |
| Checks run on a background thread and report one result per row | `hello` blocks | Blocking the UI |
| Reduced motion skips intro and tour; checks still run | the issue says so | Faking a connected state |

## Tasks

PR 1, `feat/onboarding-01-checks` (on `feat/motion`)

1. RED `core/tests/onboarding.rs::scan_ranks_projects_by_commit_days`, then
   `version_check_accepts_0_6_0_and_rejects_0_5_9`, check-result rows, the
   "Al instante" rule. GREEN `core/src/onboarding.rs`.
2. RED `protocol/tests/aval_version.rs::aval_version_sample_parses` (+ dev
   build sample). GREEN `protocol/src/aval_version.rs`.
3. RED checks tests with a fake aval path, an old version and a refused
   `hello`. GREEN the check runner.

PR 2, `feat/onboarding-02-steps`

4. `keys.style` setting and its docs row; theme choice writes
   `appearance.theme` live.
5. Project scan (`git log --since=7.days`), steps 2 and 3, "Abrir espacio",
   failure state ("Reintentar", file picker for `core.aval_path`).
6. Flow tests: `first_run_shows_onboarding`, `seen_true_after_skip`.

PR 3, `feat/onboarding-03-intro`

7. Intro animation with the dot field, honouring `motion.logo_animation`;
   `reduced_motion_skips_intro`.
8. Palette action `onboarding.open`, i18n strings, visual cases against
   `design/out/Onboarding/`, boards list in `rust.yml` and `docs/build.md`.

## Safety

The only core call is `hello`, on its own short connection. Nothing is
installed or updated. The file picker only writes `core.aval_path`.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test
visual`, `scripts/check-docs.sh`.
