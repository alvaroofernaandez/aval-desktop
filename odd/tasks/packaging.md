# macOS bundle, signing, notarisation and Linux build (#38)

Issue: #38 (size `m`). Spec: the issue body, `docs/build.md` (CI), ADR 0003.

## Goal

`scripts/bundle-macos.sh` builds `target/bundle/aval desktop.app` with the brand
icon; CI builds it on every PR, signs and notarises it only when the Apple
secrets exist, and a tag publishes `aval-desktop-<version>-macos-arm64.tar.gz`
and `SHA256SUMS`. The `linux` job builds the release binary and keeps it as an
artefact.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Bundle id `dev.aval.desktop` | The issue says "bundle id" but names none; nothing in the repo fixes one. Open question for the owner | Guessing a reverse-DNS of a domain we do not hold |
| arm64 only | The issue's hypothesis and asset name; universal waits for the owner | `lipo` of two builds |
| Committed `AppIcon.iconset/` PNGs, made by `scripts/make-iconset.sh` from the #35 masters with `rsvg-convert` | The bundle build then needs only `iconutil` (always on macOS); output is reproducible | Rendering SVG at every bundle build in CI |
| Size bands: 1024, 512, 256 from `default.svg`; 128 from `tier-128.svg`; 64, 32, 16 from `tier-64.svg` | The issue's bands | One master scaled down |
| Version read from `[workspace.package]` in `Cargo.toml` | The issue: version equals `Cargo.toml` | A second copy of the number |
| Minimum macOS 12.0 (unverified against GPUI's Metal needs) | A safe floor for arm64 Macs, to be settled by the owner | No key |
| Signing and notarisation inside `bundle-macos.sh`, chosen by environment variables; skipped with a message when absent. Without an identity the bundle gets an ad-hoc signature | Fork PRs have no secrets and must pass; Apple credentials are not available | Inventing certificates |
| Secrets only reach files in `$RUNNER_TEMP` or a temporary keychain, never a log | Never print secrets | `echo` for debugging |
| `release.yml` on `v*` tags, `contents: write` only in that job | Least privilege; `rust.yml` stays read-only | Publishing from `rust.yml` |
| Test in `scripts/tests/bundle_macos.sh` with a stub binary | The issue's first failing test; no cargo build needed | Testing through a full build |

## Tasks

One PR, branch `chore/packaging`, base `main`.

1. **Plan and deck.** This file and `docs/decks/packaging.pdf`.
2. **Test, RED.** `scripts/tests/bundle_macos.sh`: runs the script with a stub
   binary and asserts layout, `plutil -lint`, plist keys, version, the iconset
   sizes in the `.icns` and the ad-hoc `codesign --verify`. Fails: no script.
3. **Iconset and script, GREEN.** `scripts/make-iconset.sh`,
   `packaging/macos/` (`Info.plist` template, `entitlements.plist`,
   `AppIcon.iconset/`), `scripts/bundle-macos.sh`.
4. **CI.** `bundle` job in `rust.yml` (macOS, unsigned on forks), upload of the
   Linux release binary, `release.yml` (sign, notarise, staple, tar, checksums).
5. **Docs.** `docs/build.md`: bundle, secret names, skip rules.

## Not done here

Notarisation, `spctl` and `stapler` need the owner's Apple Developer ID and
secrets; the steps are written and untested against Apple. The test tag in a
fork is the owner's to run.

## Result

- `scripts/tests/bundle_macos.sh`: 19 checks ok, exit 0 (RED first: script missing, exit 1).
- Real bundle: `scripts/bundle-macos.sh` exit 0, `plutil -lint` OK, `codesign --verify --deep --strict` exit 0, inner binary alive after 3 s.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `scripts/check-docs.sh`: exit 0.
- Not verified: Developer ID signing, notarisation, `spctl`, `stapler`, the release workflow and the CI jobs (no credentials, nothing run on CI yet).
