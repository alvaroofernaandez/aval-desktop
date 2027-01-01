# Build conventions

Every issue of aval desktop builds on this page. It fixes paths, names, file
formats and commands, so code never has to choose one. A change to a rule here
is a dated amendment, as for an ADR.

Written 2026-12-08. No code exists yet. aval desktop is a Rust and GPUI app and
a client of aval core over its unix socket, JSON lines, protocol `1`
([ADR 0001](adr/0001-gpui-app-in-three-crates.md),
[ADR 0002](adr/0002-core-over-its-unix-socket.md)). The protocol it speaks is
pinned in [docs/core-contract.md](core-contract.md).

## Workspace

| Item | Rule |
| --- | --- |
| Root | A virtual workspace: `Cargo.toml` with `[workspace]` and no `[package]`. |
| `Cargo.lock` | Committed. |
| Toolchain | `rust-toolchain.toml` pins `channel = "1.100.0"`, `profile = "minimal"`, `components = ["rustfmt", "clippy"]`. |
| Edition and resolver | Edition 2024, `resolver = "3"`. `gpui-pre`, `gpui-pre-platform` and `gpui-kit` are edition 2024 ([ADR 0003](adr/0003-gpui-pin-and-terminal-from-spike.md)). |
| Platforms | macOS ships. Linux builds and tests in CI. Windows is not built until core has a Windows transport. |

Toolchain source: `rust-toolchain.toml` on the `main` branch of
`zed-industries/zed`, `channel = "1.100.0"`, read 2026-12-08. The GPUI README
says to use the latest stable Rust. Spike #3 built `gpui-pre` 0.3.16 on
1.100.0; it does not build on 1.97.1 (unstable `drop_guard` and
`trim_prefix_suffix`) ([ADR 0003](adr/0003-gpui-pin-and-terminal-from-spike.md)). `rustup` installs the pin on first
use.

### Packages

| Path | Package | Kind |
| --- | --- | --- |
| `crates/core` | `aval-desktop-core` | library |
| `crates/protocol` | `aval-desktop-protocol` | library, plus `examples/conformance.rs` |
| `crates/app` | package and binary `aval-desktop` | binary, plus `examples/bench.rs` |

`app` depends on `core` and `protocol`. `core` and `protocol` depend on no
crate of the workspace. A new dependency is added to `[workspace.dependencies]`
and used as `dep.workspace = true`.

### Layout

| Path | Holds | Never |
| --- | --- | --- |
| `crates/core/src/<feature>.rs` | Pure logic: models, rules, layout trees. One file per feature. | GPUI, I/O, the clock. Time is passed in as an argument. |
| `crates/core/i18n/` | `es.toml` and `en.toml`. | |
| `crates/protocol/src/` | Socket path rule, starting core ([ADR 0002](adr/0002-core-over-its-unix-socket.md) owns the lifecycle; this page does not restate it), line framing, client, types, events, and the `fake` test server. | GPUI. |
| `crates/protocol/src/acp/` | Client of `aval acp -- <agent>` (newline JSON-RPC 2.0 over the child's stdio): messages, client, child lifecycle. Not core: choice, marked in issue #39. | GPUI. |
| `crates/protocol/tests/fixtures/` | JSON-line fixtures for the fake server. | |
| `crates/app/src/features/<feature>/` | One folder per screen or flow: views and their effects. | A trait with one implementation. |
| `crates/app/src/theme/` | The theme module. | |
| `crates/app/src/i18n/` | Glue that sets the active catalog. | Catalog text. |
| `crates/app/assets/fonts/` | Inter and JetBrains Mono, with their licence files. | |

Feature names, for `core/src/<feature>.rs` and `app/src/features/<feature>/`.
Use these names and no others. A feature with no pure logic has no file in
`core`.

`workspace`, `terminal`, `agents`, `inbox`, `review`, `keys` (leader, keymap,
palette), `settings`, `onboarding`, `conversation`, `composer`, `history`,
`hub`, `dialogs`, `plan`, `kanban`, `panels`, `git`, `usage`, `memory`,
`water`, `app_life`.

Rules that apply everywhere:

- No webview, except to show a page as it is (ADR 0001).
- Files are named in `snake_case`. Types in `UpperCamelCase`, as Rust does.
- `unwrap()` and `expect()` only in tests.
- Code, comments and docs are in English. UI copy is Spanish and lives in the
  catalog, never in code.

## Settings

File: `${XDG_CONFIG_HOME:-~/.config}/aval/desktop.toml`. Format: TOML, read
with `serde` and `toml`.

- Missing keys take their default. Unknown keys are ignored and kept.
- An invalid file is never overwritten. The app uses the defaults, logs the
  error and shows a toast.
- A write is atomic: write a temp file in the same folder, then rename it over
  the file.
- Changes apply at once and are saved at once, as the Settings board says.
- Quiet hours and sounds live in core's `notify.toml`, not here. The desktop
  shows them and does not store them.

Key table. A key is `section.name` and is written as a TOML table `[section]`
with `name = value`. Boards are in `design/canvas/`.

| Key | Type | Default | Board | Issue area |
| --- | --- | --- | --- | --- |
| `appearance.layout` | `full`, `narrow`, `focus` | `full` | Settings | workspace |
| `appearance.theme` | `dark`, `light`, `system` | `system` | Settings | settings |
| `appearance.colors` | `ink`, `kanagawa`, `catppuccin`, `tokyo-night`, `gruvbox`, `dracula`, `nord`, `rose-pine`, `solarized`, `one-dark`, `everforest` | `ink` | Settings | settings, #21. An unknown value loads as `ink`. |
| `terminal.font_size` | integer, px | `13` | Settings | terminal |
| `language.app` | `es`, `en` | `es` | Settings | settings, #22. An unknown value loads as `es`. |
| `language.formats` | `system`, `app`, `es-ES`, `en-US` | `system` | Settings | settings, #22. `app` follows `language.app` (the board draws it). An unknown value loads as `system`. |
| `motion.reduce` | `system`, `always`, `never` | `system` | Settings | settings |
| `motion.fades` | bool | `true` | Settings | settings |
| `motion.cursor_blink` | bool | `true` | Settings | terminal |
| `motion.logo_animation` | bool | `true` | Settings | onboarding |
| `notifications.toast_on_done` | bool | `true` | Settings | inbox |
| `notifications.unread_badge` | bool | `true` | Settings | inbox |
| `water.enabled` | bool | `false` | Settings, Water | water |
| `water.interval_min` | `30`, `45`, `60`, `90` | `45` | Settings, Water | water. unverified: the default; the Water board draws 45. |
| `water.wait_for_agent` | bool | `true` | Settings, Water | water. unverified: the default; the Water board draws it on. |
| `onboarding.seen` | bool | `false` | Onboarding | onboarding |
| `keys.style` | `standard`, `vim` | `standard` | Onboarding | onboarding. unverified: both presets bind the same keys until #8 settles the Vim preset. |
| `core.aval_path` | string | `""` | none | protocol. Empty means find `aval` on the `PATH` of the resolved login-shell environment ([ADR 0002](adr/0002-core-over-its-unix-socket.md)). |
| `editor.command` | string, a template with `{path}`, `{line}`, `{col}` | `""` | none | terminal. Split into arguments without a shell and run in the resolved login environment. Empty means `open {path}` (no line); on Linux the app uses `xdg-open {path}`. |

Notes:

- The Settings board also draws "Sonidos". That switch edits core's
  `notify.toml`, so it has no key here.
- The Leader and Palette boards add no key. Their bindings are in
  `desktop-keys.toml`.
- `terminal.font_size` has no stated range on the board. unverified: the
  limits. Issue #4 sets them and adds a test.
- The zoom shortcuts (`app.zoom_in`, `app.zoom_out`, `app.zoom_reset`) step
  `terminal.font_size` by 1 px inside its 9 to 24 range, apply it to every open
  terminal and write it to `desktop.toml` (the rest of the file is kept; an
  invalid file is left alone). They add no key.
- The editor command (#16) has no Settings row (no board). The agent mode (#17)
  has no board and no fixed name yet; its issue adds a row to this table in the
  same pull request.
- The Settings board shows a `Conexión` section and a `Teclado` section. They
  show state and the keymap file. They add no key.

In code: one `Settings` struct in `crates/core/src/settings.rs` with
`#[serde(default)]` on every section, parse and render functions that take and
return strings, and no file access. `crates/app/src/features/settings/` does
the reading, the atomic write and the toast.

## Keymap overrides

File: `${XDG_CONFIG_HOME:-~/.config}/aval/desktop-keys.toml`.

- The defaults are compiled into `crates/core/src/keys.rs`: the leader key
  `ctrl-space` (the Leader board), the palette `cmd-k`, and the leader table
  of the Leader board.
- The file has one table, `[bindings]`. Each entry maps an action id to a
  chord: `"pane.split_right" = "cmd-e"` (issue #8). An empty string removes a
  default binding. A bad entry or two actions on one chord is reported and the
  defaults stay for it.
- Action ids are `<noun>.<verb>` in snake case and live in one registry in
  `crates/core/src/keys.rs`. The palette lists the same registry.
- An invalid file follows the same rule as the settings file: defaults, log,
  toast, never overwritten.

## State

File: `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/state.json`. It holds
window size and position, split ratios and the last focused space. It is
written atomically, on quit and on a 2 s debounce after a change. A missing or
invalid file means defaults. The app never shows an error for it.

## Logs

| File | Holds |
| --- | --- |
| `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/desktop.log` | The app's own log. |
| `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/core.log` | Stdout and stderr of a core the app spawned. The app only appends to it through the spawn ([ADR 0002](adr/0002-core-over-its-unix-socket.md)). It never rotates it. |
| `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/pins.json` | The pins of the "Fijados" bar (#16), keyed by repo root. Written atomically (temp file, then rename). A file that is not valid pins loads as empty and is never written over. |
| `${XDG_STATE_HOME:-~/.local/state}/aval/desktop/history.json` | The desktop's own past-conversation records and the ids it deleted (#41). Core's `history.search` has no delete, so a deleted Claude Code id stays here and is hidden from its rows. Written atomically; an invalid file loads as empty and is never written over. |

- Library: `tracing` with `tracing-subscriber`, a `fmt` layer with ANSI off,
  writing to `desktop.log`.
- At start the previous `desktop.log` is renamed to `desktop.log.1`, replacing
  an older one.
- Level: environment variable `AVAL_DESKTOP_LOG`, in `EnvFilter` syntax,
  default `info`. An invalid value falls back to `info` and logs a warning.
- At start the app links to core on its own thread (`features/workspace`),
  starting core when its socket does not answer, and logs `core link` at each
  state and `core tree` at each tree. To try it without touching the running
  core, point `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` and `XDG_CONFIG_HOME` at a
  temp dir: `cargo run -p aval-desktop` then starts its own core there.
- Never log PTY bytes, form answers, secret names or values, or file
  contents. A core error logs its `code` and `message`.

## Strings and i18n

- Catalogs: `crates/core/i18n/es.toml` is the default and the fallback;
  `en.toml` has exactly the same keys and `{placeholders}`.
- Keys are flat and dotted: `<feature>.<thing>`, for example
  `settings.theme.title`. A TOML file is one table of string values.
- Catalogs are embedded with `include_str!`. No new dependency.
- Lookup: `crates/core/src/i18n.rs` exposes `t(key)` and
  `t_with(key, &[("name", value)])`. A `{name}` in the text is replaced by the
  value. `t` reads the active language (`set_language`). A key the active catalog
  lacks shows the Spanish text and logs a warning; a key neither has returns the
  key itself.
- Keys are written as string literals in calls to `t(` and `t_with(`, so a
  test can find them.
- Two tests live in `crates/core/tests/i18n.rs`:
  1. Every key used in the source of the three crates exists in `es.toml`.
  2. The key set of `en.toml` equals the key set of `es.toml`
     (`crates/core/tests/i18n_en.rs` also checks the placeholders).
- UI copy is the Spanish on the boards. [design/copy.md](../design/copy.md)
  has the rules. Where a board and a SPEC disagree, the board wins.
- Core errors: the desktop maps each core error `code` to the key
  `core.error.<code>`. The `message` is logged and never shown. The codes of
  protocol `1` are `version`, `handshake`, `peer`, `bad_request`, `not_found`,
  `agent_busy`, `ambiguous`, `dirty`, `has_children`, `not_running`,
  `timeout`, `stale`, `spawn` and `internal`. A code the table does not know
  maps to `core.error.internal`. A test checks that every listed code has a
  key. What the desktop does on each code is in
  [docs/core-contract.md](core-contract.md), section 5.

## Theme and design

- Colours, sizes, radii, type and motion come only from
  [design/tokens.json](../design/tokens.json), through
  `crates/app/src/theme/`. The module is written by hand.
- `crates/app/tests/theme.rs` reads `tokens.json` with `include_str!` and
  compares every value with the module. It fails on any difference.
- `crates/app/tests/no_literals.rs` fails when a colour literal appears in
  `crates/app/src` outside `theme/`.
- Fonts: Inter (400, 500, 600, 700) and JetBrains Mono (400, 500), bundled in
  `crates/app/assets/fonts/` under the SIL Open Font License, with the licence
  files beside them. unverified: the exact font file names and the licence
  texts; no font file is in the repository yet.
- The module keeps colours the boards keep for themselves (brand logos, image
  thumbnails, the water reminder) in the feature that draws them, with a
  comment that names the board.

## Tests and checks

| Command | Gate |
| --- | --- |
| `cargo fmt --all --check` | Format. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Lints. |
| `cargo test --workspace` | Tests. |
| `scripts/check-docs.sh` | Docs. |
| `node --test design/tools/` | The boards, when `design/` changes. |

| Crate | Tests |
| --- | --- |
| `core` | Plain unit tests. No GPUI, no files, no clock. |
| `protocol` | Against the `fake` server: a unix socket in a temp directory, fed by JSON-line fixtures under `crates/protocol/tests/fixtures/`. |
| `app` | `#[gpui::test]` with GPUI's test context. |

Fixture format, one file per scenario, `<name>.jsonl`. It mirrors aval's
conformance scripts. Each line is one of:

- `{"recv": {...}}`: a request the client must send. The listed fields must be
  present. Extra fields pass.
- `{"send": {...}}`: a line the fake server sends.
- `{"close": true}`: the fake server closes the connection.

A string `"@name"` in a `recv` binds the value the client sent (its request
id), and a later `send` repeats it.

The fake plays one connection at a time, in accept order, so a script that
waits for a request blocks the next connection's `hello`. A client that opens
two connections (the terminal wire opens the subscribed one first) is tested
with the scripts in that order, the subscribed one ending by closing.

TDD: a failing test first, one that fails on its assertion, then the minimum
code, then refactor. A test of timing uses GPUI's test clock or a time passed
in, never a sleep.

## CI

File: `.github/workflows/rust.yml`. The `docs` workflow stays as it is. Read-only
token, no secrets, actions pinned by commit SHA, as in `docs.yml`.

| Job | Runner | Does |
| --- | --- | --- |
| `check` | `macos-latest` | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. |
| `linux` | `ubuntu-latest` | Installs the system packages below, then `cargo build --workspace`, `cargo test --workspace`, then `cargo build --release -p aval-desktop`, uploaded as the artefact `aval-desktop-linux-x86_64` (not released). |
| `bundle` | `macos-latest` | `scripts/tests/bundle_macos.sh`, `scripts/bundle-macos.sh`, then `scripts/smoke-bundle.sh`. Always unsigned (ad-hoc): `rust.yml` has no secrets, so fork PRs pass. Uploads the bundle as an artefact. |
| `conformance` | `ubuntu-latest` | Installs Go and aval v0.6.0, builds the adapter, runs the suite. |

System packages for `linux`, verified by #30 on `ubuntu-latest` on 2026-12-10.
A run with no cache built and linked `aval-desktop`, with the `wayland` and
`x11` features of `gpui-pre-platform`, and passed the tests. It installed only:

`libfontconfig-dev libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev`.

The runner image already has the compilers, `cmake` and `pkg-config`. That list
was trimmed from Zed's `script/linux`, read 2026-12-08. The packages dropped
from it (`libasound2-dev`, `libglib2.0-dev`, `libva-dev`, `libvulkan1`,
`libzstd-dev`, `libssl-dev` and others) were not needed to build. unverified:
what running a window on Linux needs at runtime (Vulkan, a display); no test
opens one yet.

Conformance job:

1. Set up Go.
2. `go install github.com/alvaroofernaandez/aval/cmd/aval@v0.6.0`, then put
   `$(go env GOPATH)/bin` on `PATH`. unverified: that the module path installs
   as written; the first run of the job checks it.
3. `cargo build -p aval-desktop-protocol --example conformance`
4. `aval ctl conformance --protocol 1 -- target/debug/examples/conformance`

The runner contract is in [docs/core-contract.md](core-contract.md), section
13.
For each case the runner listens on a temporary unix socket, starts the
adapter, plays the case's script and compares what the adapter printed. It
prints `ok` or `FAIL <case>: <reason>` per case and exits 1 when any case
fails.

The adapter, `crates/protocol/examples/conformance.rs`, reads three
environment variables:

| Variable | Holds |
| --- | --- |
| `AVAL_CONFORMANCE_SOCKET` | The socket to connect to. The adapter uses it instead of the path rule. |
| `AVAL_CONFORMANCE_CASE_FILE` | The case file (JSON): `client` steps, `script`, `expect`. |
| `AVAL_CONFORMANCE_PROTOCOL` | The protocol version. |

It connects through the same client code the app uses, with the handshake. For
each step it prints one JSON line to stdout and exits 0:

| Step | Line |
| --- | --- |
| connect | `{"connect": "ok"}`, or `{"connect": "error", "code": "<code>"}` (`""` when the failure is not an error response) |
| `{"call": method, "params": ...}` | `{"result": ...}` or `{"error": {"code", "message"}}` |
| `{"events": n}` | `n` lines `{"event": <the event as received>}`, in arrival order |

## Packaging

Added for #38. macOS ships, arm64 only; universal is for the owner to settle.

`scripts/bundle-macos.sh` builds `target/bundle/aval desktop.app`: the release
binary, `Contents/Info.plist` from `packaging/macos/Info.plist` (version taken
from `[workspace.package]` in `Cargo.toml`), and `AppIcon.icns` made with
`iconutil` from `packaging/macos/AppIcon.iconset/`. The bundle does not embed
core; `core.aval_path` finds `aval`.

| Item | Value |
| --- | --- |
| Bundle name | `aval desktop` |
| Bundle id | `dev.aval.desktop`. Not fixed by the issue; the owner confirms or changes it in `Info.plist`. |
| Minimum macOS | 12.0. unverified: GPUI's own floor; the owner confirms it. |
| Entitlements | `packaging/macos/entitlements.plist`, empty: hardened runtime with no exception. |

The iconset PNGs are committed. `scripts/make-iconset.sh` renders them from the
masters in `crates/app/assets/icons` (needs `rsvg-convert`): 256 px and above
from `default.svg`, 128 px from `tier-128.svg`, 64 px and below from
`tier-64.svg`.

`scripts/tests/bundle_macos.sh` runs the script with a stub binary and asserts
the layout, `plutil -lint`, the plist keys, the version, that every size of the
icon comes out of the `.icns`, the ad-hoc signature, and that no secret reaches
the log. The `bundle` job runs it.

`scripts/smoke-bundle.sh [bundle]` launches the built bundle with its own
config, state and runtime folders, checks the process is alive after 3 s, asks
it to quit (Apple Events, then `SIGTERM` after 15 s) and exits 0 when it is
gone. The `bundle` job runs it after the build.

Environment of the script, all optional. The script never prints a value.

| Variable | Does |
| --- | --- |
| `AVAL_BUNDLE_BINARY` | Use this binary instead of `cargo build --release`. |
| `AVAL_BUNDLE_OUT` | Output folder, default `target/bundle`. |
| `APPLE_SIGNING_IDENTITY` | Developer ID Application identity in the keychain. Absent or `-`: ad-hoc signature and no notarisation. |
| `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD` | `notarytool` credentials. With a real identity and all three set, the script notarises, staples and runs `stapler validate`. Otherwise it says `notarisation skipped`. A rejection exits 1 and prints the `notarytool log`. |

### Updates

Added for #37. The app checks the GitHub releases of the repository named in
`[workspace.package] repository` (`Cargo.toml`), through `curl`: no crate of the
workspace does HTTP, and a TLS client is a heavy dependency for two requests.

| Step | Does |
| --- | --- |
| Check | `GET /repos/<slug>/releases/latest`, 15 s limit, on its own thread. A failure is logged and keeps the pill hidden; Ajustes > App shows its card. |
| Cache | A result is kept 6 h in `state.json` (`last_check`, `latest_version`). "Buscar actualizaciones" ignores it. |
| Skip | "Omitir esta versión" writes `skipped_version` to `state.json`, keeping its other keys. |
| Download | `releases/download/v<version>/aval-desktop-<version>-macos-arm64.tar.gz` and `SHA256SUMS`, hashed while streaming. A mismatch shows "La descarga no coincide" and installs nothing. |
| Install | Extract beside the running `.app`, `codesign --verify --deep --strict`, move the old bundle aside, move the new one in, delete the old; the old comes back if the move fails. Outside a `.app` or under `AppTranslocation` it fails with the board's cards. |

The updater is off by default (`Updater::off()`); only the window turns the live
feed on, so tests never reach the network. Tests use a local fake server
(`crates/app/tests/support/http.rs`). unverified: an update against a real
release and a signed bundle (needs a published release).

### Release

File: `.github/workflows/release.yml`, on a `v*` tag. The tag must equal
`v<version>` of `Cargo.toml`. Only the `macos` job has `contents: write`. It
imports the certificate into a temporary keychain, runs the script, checks
`codesign --verify --deep --strict`, `spctl --assess --type execute` and
`stapler validate` when the bundle was notarised, and attaches
`aval-desktop-<version>-macos-arm64.tar.gz` and `SHA256SUMS` to the release
with `gh release`. With no secrets it builds unsigned and says so in the job
summary.

Repository secrets (names proposed, to be confirmed with the owner; none is
in the repo):

| Secret | Holds |
| --- | --- |
| `APPLE_CERTIFICATE` | The Developer ID Application certificate and key as a base64 `.p12`. |
| `APPLE_CERTIFICATE_PASSWORD` | The password of that `.p12`. |
| `APPLE_SIGNING_IDENTITY` | The identity name, `Developer ID Application: <name> (<team id>)`. |
| `APPLE_ID` | The Apple ID used by `notarytool`. |
| `APPLE_TEAM_ID` | The Apple developer team id. |
| `APPLE_APP_PASSWORD` | An app-specific password for that Apple ID. |

Signing, notarisation, `spctl` and `stapler` need the owner's Apple
credentials and have not run against Apple: unverified until a test tag runs
in a fork or the repository.

## Benchmarks

Harness: `crates/app/examples/bench.rs`.

```
cargo run --release -p aval-desktop --example bench -- <scenario>
```

Each run writes `target/bench/<scenario>.json`:

```json
{ "scenario": "key-to-paint", "commit": "<git sha>", "date": "<ISO 8601>",
  "machine": "<model, cpu, os>", "unit": "ms", "samples": 1000,
  "p50": 0.0, "p95": 0.0, "p99": 0.0, "max": 0.0 }
```

A run is recorded by hand in `docs/bench.md`: one row per run with the date,
the machine, the commit and the numbers. A number without those three is not a
result. Run on a quiet machine, on power, release build, three times, and
record the median run.

| Scenario | Measures | How |
| --- | --- | --- |
| `key-to-paint` | Time from a key press to the frame that shows it. | Focus a terminal on a `cat` echo. Take a timestamp, inject one key event, stop at the end of the first frame whose grid holds the echoed character. 1000 keys, 20 ms apart. Report the percentiles. |
| `flood` | The window while a terminal floods. | Run `yes` in a terminal for 10 s. Report frames per second, the p95 frame time, the p95 `key-to-paint` of a key sent every 100 ms during the flood, and peak resident memory. |
| `launch` | Time to a usable window. | From process start to the end of the first frame that shows the workspace with core connected. 10 cold starts, report the median and the max. |
| `palette-500` | One keystroke in the palette. | Load 500 actions, type a query one character at a time, and take the time from each key to the end of the frame that shows the filtered list. |
| `diff-2000` | Opening a large diff. | Open a diff of 2000 lines. Report the time to the first frame, then the p95 frame time over a scripted scroll to the end. |
| `idle` | CPU of a window with animation-capable parts and nothing animating. | Show a still LED and an idle dot field for 30 s. Once per second take the process CPU time (`ps -o time=`) and report the mean percent of one core. The shared motion clock must not be running. |
| `agent-event` | An agent event on screen (#5). | Keep 40 agents in a roster, apply one `agent.state` event per sample and take the time from `Tracker::on` to the end of the paint of the agents panel. 400 events, 5 ms apart. The limit is a p95 under 50 ms; the socket read and the GPU present are not in it. |
| `table-10000` | Scrolling a large table panel (#15). | Show a `table` panel of 10 000 rows in the frame and scroll it from the top to the end in steps of 25 rows. Take the time from each scroll to the end of the paint of the next frame. The limit is a p95 under 16.7 ms; the GPU present is not in it. |

Targets in the issues: the palette filters 500 actions in under 16 ms per
keystroke (#8), and a window that is usable in under 1 s (#4, "usable" is the
`launch` definition above). The other scenarios have no target. Spike #3
records the first numbers ([ADR 0003](adr/0003-gpui-pin-and-terminal-from-spike.md)). Inject a key with
`cx.update_window(handle.into(), |_, window, cx| window.dispatch_keystroke(..))`,
never inside an update of the root view. The frame ends when the paint closure
of a `canvas` element runs. On macOS the bench runs as a launched `.app` with
`inactive_frame_interval: None`, and records whether the window was key: a
window that is not key is capped at 30 fps.

## Visual check

Mechanism: a macOS-only test that renders the real view off-screen to an image
and compares it with the board PNG.

- **Render.** GPUI's `VisualTestAppContext` renders with the real Metal
  platform and a test dispatcher. Its `capture_screenshot(window)` returns an
  `RgbaImage` read from the render texture and needs no visible window. Source:
  `crates/gpui/src/app/visual_test_context.rs` on `main` of `zed-industries/zed`,
  read 2026-12-08. The Linux test platform does not render: its
  `render_to_image` returns "no HeadlessRenderer configured". So the check runs
  in the `check` job on macOS only.
- **Reference.** `node design/tools/shoot.mjs <Board>` writes
  `design/out/<Board>/<theme>-<scene>.png` (git-ignored). The test reads that
  file and skips with a message when it is missing. The `check` job runs
  `shoot.mjs` first, for the boards that have a visual test.
- **Compare.** The test uses the `image` crate (crates.io 0.25.10, checked
  2026-12-08). A pixel differs when any channel differs by more than 24 of 255.
  The test fails when more than 1.5% of the pixels differ. On a failure it
  writes `target/visual/<Board>/<view>.diff.png` and the app image, and prints
  both paths. Text is drawn by Chrome in the reference and by Metal in the
  app, so edges differ. The threshold absorbs that. The first screen issue
  calibrates both numbers (see below).
- **Why this one.** It runs in CI, needs no window server session, and gives
  a number a test can assert. A debug flag plus `screencapture` needs a live
  desktop and a window id, and is not repeatable in CI.
- **Harness.** `crates/app/tests/visual.rs` is a `harness = false` target with
  its own `main`: `VisualTestAppContext::new(gpui_platform::current_platform(false))`
  panics with "Mac platform not created on main thread" under libtest. Run it
  with `cargo test -p aval-desktop --test visual [-- <filter>]`. A screen test
  captures its window with `capture_screenshot` and calls
  `assert_matches_board(board, view, image, crop)` from
  `crates/app/tests/support/visual.rs`. On Linux the capture case prints a skip
  line; the comparer cases run everywhere.
- **Features.** `capture_screenshot` returns "render_to_image not implemented
  for this platform" unless `gpui_platform` has `test-support` too (it turns on
  `gpui_macos/test-support`). Both `gpui` and `gpui_platform` take it as
  macOS-only dev-dependencies of `app`. Verified 2026-12-10: a 320x200 window
  gives a 320x200 image at scale 1, like `shoot.mjs`
  (`--force-device-scale-factor=1`).
- **Calibration** (2026-12-10, #9, Led board, `lg`, `done` and `error`, dark
  and light). Chrome and Metal round the dot edges differently: the largest
  channel difference was 19, and 1.52% of the pixels differed by more than 16,
  none by more than 24. So a pixel differs above 24 of 255 and the 1.5% limit
  stays. Drawing `error` where the board has `done` differs on 12.12% and
  fails. The `check` job runs `node design/tools/shoot.mjs Led Brand Settings TitleBar Sidebar Workspace CoreStates Modals DecisionQueue Palette Leader Agents Inbox Review Toasts AppLife Motion HubGuard HubSecrets HubRelay HubBackups Decks HubNotes HubSkills ModalsDestructive Transcript Composer ComposerStates History SessionChips Subagents` before
  the tests. unverified: text edges; the first screen with text rechecks both
  numbers.
- **Brand board** (2026-12-10, #35, 38 views, 16 px marks on a 64 px page).
  37 views pass under 1.5%. The macOS wordmark is letters about 5 px high, and
  their antialiased edges differ on 4.32% of the page, so it alone gets
  `WORDMARK_DIFF_RATIO` = 5%. Moving it down 1 px differs on 10.94% and fails;
  drawing Claude in ink instead of its colour differs on 3.61% and fails.
- **Hub boards** (2026-12-18, #47 #49, 6 views so far: Guard, Secretos and
  Relay, dark and light, the 1184x744 sheet cropped from the 1280x820 board
  and shot in tiles; `crates/app/tests/support/hub.rs`). `HubView` is built
  inside the scene and filled with fixed fixtures; no core and no reads run.
  These pages are not built to the board yet (no top search box, no nav count
  badges, Guard has no segmented level control, Secretos has no
  environment tabs), so each limit is the measured drift plus about 1.5 points
  for the CI runner and guards against regression, not a match: Guard 16.98 and
  16.75% (limit 18.5%), Secretos 11.32 and 10.67% (13% and 12.5%), Relay 13.08
  and 15.32% (14.5% and 17%). A light sheet against the dark board differs on
  98.22% and fails. Pages that show relative times ("hace 2 h") use fixture
  times relative to now, so the text is stable.
  The second set (#12 #48 #50 #51): Backups with the Restaurar dialog open, as
  the board draws it, 7.66 and 11.95% (limits 9.2% and 13.5%); Decks 20.65 and
  35.91% (22.2% and 37.5%; the board's slide preview is dark in both themes and
  the app has none); Notes 17.31 and 16.68% (18.8% and 18.2%); Skills 12.76 and
  12.77% (14.3%); Herramientas 11.87 and 11.77% (13.4% and 13.3%). The two
  preview scenes of HubSkills, the dialog "¿Desactivar X?" open (`preview`:
  playwright over the probed tools; `preview-used`: aval-tdd over the skills):
  7.36 and 9.43% (limits 8.9% and 10.9%), 8.16 and 9.93% (9.7% and 11.4%). The
  dialog draws the board's meter bar, "Vista previa" chip, icons, "esc para
  cancelar" hint and five-line change list; what is left is the frame offset
  every hub page has. A page with no dialog differs on 75.79% and fails.
  ModalsDestructive (#47) is compared dialog by dialog, each cropped from its
  place on the sheet: the secret 7.70 and 7.68% (limit 9.2%), the test
  environment's reset 7.97 and 8.08% (9.5% and 9.6%) and removal 7.55 and 7.71%
  (9.1% and 9.2%), uninstall 9.71 and 9.87% (11.2% and 11.4%), the copy of a task
  5.85 and 5.81% (7.4% and 7.3%), its refusals for uncommitted changes 6.09 and
  6.30% (7.6% and 7.8%) and for running terminals 7.04 and 7.33% (8.5% and 8.8%);
  what is left is text edges. The secret dialog in the removal's place fails. Memoria: the `Memory` board draws a 260 px
  sidebar panel, not a hub sheet, so the app's memory column is drawn at the
  panel's 242 px width, where the board puts it, and the 242x620 crop from
  (1023, 119) is compared for each filter, dark only: all 11.60% (limit 13.1%),
  decision 8.41% (10.0%), error 6.73% (8.2%), patron 6.08% (7.6%), hallazgo
  6.01% (7.5%). What stays out of it: the board's "Abrir en panel" button
  (hidden until spike #3), text edges and the panel header and tabs, which are
  the app's frame. The error filter against the `all` board differs on 13.54%
  and fails. The board has no light scene, so light has no reference and is
  not compared; the two whole-page scenes (dark, light) are still only shot to
  `target/visual/Memory/hub-*.app.png`. Every run writes
  `target/visual/<Board>/<view>.app.png` and `.diff.png`.
- **Settings board** (2026-12-10, #32, five dark scenes, the 960x720 dialog
  cropped from 1280x820). The first screen with text: all five pass under the
  1.5% limit and channel tolerance 24, so both numbers stay. GPUI rounds a
  centred half pixel toward zero (`taffy.rs`, "Midpoints are rounded toward
  zero") and Chrome rounds it down the page, so text and controls centred in
  an odd height drew 1 px high (2.05-2.86%). One extra top pixel in the header
  and the rows fixes it for children of either parity. Moving the dialog 1 px
  down differs on 3.05-4.54% and 1 px right on 2.37-3.32%; both fail.
- **TitleBar board** (2026-12-10, #4, eight scenes: dark and light x `ok`,
  `connecting`, `reconnecting`, `mismatch`; 1280x36, no crop). The scenes pin
  the theme. GPUI rounds a text box's width up where Chrome keeps the
  fraction, so labels and chips grow by under 1 px each and the drift builds
  up to 3 px at the plus button and 1 px at the right end. Text also sat 1 px
  high, fixed with a 1 px offset on labels, as in Settings. The scenes differ
  on 3.83-5.91%, so the 1.5% limit cannot hold; the title bar alone gets
  `TITLEBAR_DIFF_RATIO` = 7% (channel tolerance 24 stays). Drawing the bar 8 px
  to the right fails it. It does not tell one chip from another: a scene drawn
  for the next one differs on 5.35-6.78%, so the chip text is checked by the
  `title_bar_model` tests, not by pixels. The `check` job shoots `TitleBar`
  too.
- **Sidebar board** (2026-12-10, #4 PR 3b, 10 views: five `active` rows, dark
  and light, 260x772 shot in 300 px tiles). Light differs on 1.33-1.35%; dark
  on 1.48-1.80% (light text on near-black edges differs more), so the sidebar
  gets `SIDEBAR_DIFF_RATIO` = 2%. A wrong active row differs on 7.45% and an 8 px shift on
  8.59%; both fail. The board's `<button>`s keep the browser's side padding, so
  its 14 px plus and gear icons draw 10 px; the view draws 10. The board hardcodes the
  monograms `d` and `f` for `aval-desktop` and `dotfiles`; the view uses the first letter.
- **Agents board** (2026-12-10, #5 PR 4, 2 views: dark and light, the panel's top
  182 px of the 260x772 aside placed in a 1280x820 window). Only the top is
  compared: the rows below it carry the model, the effort and the line of what a
  working agent does, and core reports none of them (`agents` has state, age and
  spend), so those rows are shorter than the board's and the confirm box sits
  16 px higher. The tab strip (five tabs are not built) and the first row's meta
  line are masked. Dark differs on 6.44% and light on 6.24%, mostly text that
  Chrome and Metal place differently, so `AGENTS_DIFF_RATIO` = 7.5%. The panel 8 px
  down differs on 21% and fails (`agents::shift_fails`). The confirm and result
  boxes are not compared by pixels.
- **Modals board** (2026-12-10, #36, the anatomy dialog, 520x330 shot alone).
  The board draws ten numbered badges over it, so the comparer takes `masks`
  (rectangles ignored and left out of the total) and the case masks them:
  9.4% falls to 8.29%. The rest is text, which Metal sets 1-2 px above Chrome;
  the buttons row alone differs on 22.5%, so 1.5% cannot hold and the case uses
  9%. unverified: a board scene without text.
- **Workspace and CoreStates boards** (2026-12-10, #4 PR 3c: eight Workspace
  scenes, dark and light x four `core` values, and three dark CoreStates
  scenes; 1280x820 shot in 960x360 tiles, as the macOS runner clips a window
  past 1024 px wide and about 645 high). Panes are empty boxes until PR 4, so
  a scene is compared on parts, each with its own limit: the title bar
  (`TITLEBAR_DIFF_RATIO`), the sidebar (`SIDEBAR_DIFF_RATIO`), the top edge of
  the three panes and, off CoreStates, their bottom edge
  (`FRAME_EDGE_RATIO` = 1%; measured 0.41-0.52%, corner antialiasing), and in
  CoreStates the banner card (`BANNER_DIFF_RATIO` = 3%; measured 0.68% connecting, 1.21%
  reconnecting, 2.40% mismatch, text edges). The Workspace board draws no
  banner, so its scenes clear it. Two negatives: the wrong focused pane differs
  on 10.2-10.4% of the top edges, a window drawn 8 px down on 10-31%, and a
  window without the banner on 10.3% of the edges and 13.7% of the card; all fail.
  The scrim is the `scrim` token at the board's 45% alpha, in both themes.
- **DecisionQueue board** (2026-12-10, #36, the pending docked card, 464x228
  at (289, 475), dark and light, shot alone). The card differs on 8.87% dark
  and 8.96% light, all of it text edges (rows align to the pixel; Metal draws
  thinner, narrower glyphs), so the case uses 9%, not 1.5%. The board's
  countdown ring and "4:32" are masked: the PTY MVP shows the age instead. The
  board's focus ring on "No permitir" is not drawn (the answers are off until
  aval#412). The card 8 px to the right differs on 14.21% and fails. The
  receipt, stale and "Reconectando…" states have no static board view (the
  receipt exists only after a click; the others are undrawn), so only model
  and window tests cover them.
- **DecisionQueue board** (the queue panel, 380x246 at (744, 40), dark and
  light, shot alone, hung by `open_anchored` 40 px from the top and 156 px from
  the right of a 1280 px window). Measured locally 3.26% dark and 2.85% light
  (the same at #111 and at main); the macOS runner gave 2.85% light with 3.26% or
  3.92% dark and, on some runners, 4.59% light for the same code, so the limit is 6%. Masked: each row's time cell and chevron (the board counts
  "6 min / sin límite", the PTY MVP shows "hace 6 min"), the pane logo at each
  row's start, and the footer's "Pulsa una para ir a ella". What is left is
  text edges, plus the first line of each row sitting about half a pixel off.
  Shifted 8 px it fails (15.86%).
- **Inbox board** (2026-12-10, #10, the bell menu, 380x370 at (892, 40), dark
  only: the board has one view; shot alone, hung 8 px from the right). Measured
  5.83%, all text edges and the unread rows' title baseline, so the limit is 7%.
  Masked: the close button the board draws on its first row. Shifted 8 px it
  differs on 14.89% and fails.
- **Transcript board, edit card** (2026-12-18, #39, 680x291 at (728, 216), dark
  only). Measured 5.03%, all text edges (the board colours the syntax, the app
  draws plain text), so the limit is 6.5%. Shifted 8 px it differs on 9.71% and
  fails. Masked: the board's "−4" (the scene has two lines out), its row 12
  (context where the reducer has an added line) and the "Plegar" chevron, which
  is not built. "10 líneas más" is a label, not a button, until the card folds.
- **Transcript board, answers** (2026-12-18, #39, "llegando" 680x98 at (32, 1728)
  and "terminada" 680x313 at (32, 1864), dark only). Measured 2.93% and 4.56%
  (text edges; the board colours the Rust syntax), so the limit is 5.5%.
  Shifted 8 px the finished answer differs on 7.40% and fails. Masked: the
  paragraphs with inline code (a text run cannot change the size, so the app sets
  the code at 14 px where the board has 13 and the line breaks elsewhere), the
  caret, and in the finished answer the code header (language mark, path, copy)
  and the hover actions, none of which are built.
- **Composer board** (2026-12-18, #40, the box alone, 680x112, dark only; shot with
  `node design/tools/shoot.mjs Composer ComposerStates`). Measured 5.32% idle, 5.26%
  typing, 8.38% running and 2.83% permission, so the limits are 6.9%, 6.8%, 9.9% and
  4.3% (measured + 1.5 points). All text edges (the app's text runs about 3% narrower than
  the board's Inter). Detener with its orbit ring, still as under reduced motion, is also compared
  alone (2027-01-01, 36x36 at (631, 67)): 2.01% dark and 2.16% light, limit 3.6%; without the ring
  it gives 5.48% and 5.25%. Not compared: the ring turning. Masked: the chips row up to the context's number (attach and
  effort are not built, and the agent chip names the agent, not the model). The context ring under that mask is
  checked by its own points, arc and track, not by a share of pixels (2027-01-01): without its arc it gives 11.75%, drawn right 12.50%. Permission is compared on the `ComposerStates` sheet
  at (28, 1018): the Composer shot of that state dims the box over the page's white, not
  over the window colour. The typing box shifted 8 px differs on 8.08% and fails.
  Slash, mention, model, offline and the light variants (2026-12-19, same crop and mask; the menus
  and the picker open above the box, outside the 680x112 crop): measured and limit, in %, dark
  slash 2.18 / 3.7, mention 2.54 / 4.1, model 5.27 / 6.8, offline 8.34 / 9.9; light idle 5.08 / 6.6,
  typing 5.13 / 6.7, running 6.95 / 8.5, permission 2.94 / 4.5 (on `ComposerStates`), slash
  0.64 / 2.2, mention 1.36 / 2.9, model 5.06 / 6.6, offline 8.10 / 9.6. The offline strip now
  draws as the board does (plain text, no pill), the box border is the fail colour and the send
  button is disabled while offline. The open menus (2027-01-01) are
  compared on the `ComposerStates` sheet: "Comandos" at (28, 480), 680x210, dark 4.70 / 6.2, light
  4.95 / 6.5; "Archivos" at (732, 160), 520x162, dark 0.56 / 2.1, light 0.75 / 2.3, less the part
  the sheet's "modelo" menu covers. Gap: the agent picker has no case, because the sheet draws its
  group headers broken (a block inside a paragraph); it follows `design/canvas/Composer.dc.html`.
- **History board** (2027-01-01, #41, the picker, 680x560 at (300, 120), five scenes, dark and
  light; the window behind is not drawn). Measured and limit, in %, dark list 7.23 / 8.8, search
  4.12 / 5.5, rename 7.37 / 8.9, delete 6.34 / 7.9; light list 7.43 / 9.0, search 4.25 / 5.5,
  rename 7.59 / 9.1, delete 7.19 / 8.7; empty is under 3.0 in both. Text edges, plus the board's
  scrollbar, which the app does not draw. The search limit stays under the 5.64% the scene gave
  when the matched words broke the second line into several. The list 8 px off differs on 10.53%
  and fails.
- **SessionChips board** (2027-01-01, #42, the chip row, 477x28 at (28, 154), dark and light).
  Each chip is shot alone and placed where the board draws it: GPUI rounds the width of a text up,
  so over the whole row the chips drift by up to 4 px. Measured 6.20% dark and 5.77% light, so the
  limit is 7.7%; what is left is text edges. Shifted 8 px it differs on 19.74% and fails. The
  helpers' pulse is drawn at its lowest, as the sheet was shot.
  The processes card (460x178 at (860, 528)) is shot with the pointer on its last row, as drawn.
  Measured 2.24% dark and 1.85% light, all text edges, so the limit is 3.8%. Shifted 8 px it
  differs on 8.54% and fails.
  The changes card (440x289 at (948, 155)) is shot with the pointer on its first file. Measured
  2.78% dark and 2.69% light: text edges, and the button, which says "Revisión" as the rest of the
  app does where the board says "Review". The limit is 4.3%; shifted 8 px it differs on 10.61%.
  The ring's card (372 px wide at (233, 362)) is compared in the three parts it shares with the
  board: the title, "Hacer sitio" and relay. Measured 1.70% dark and 1.44% light, all text edges,
  so the limit is 3.2%; shifted 8 px it differs on 11.09%. Masked, because nothing reports them:
  the breakdown by kind (aval#471) and "Hacer sitio automáticamente". Nor is "Seguir en una
  conversación nueva" drawn: core has no way to start a relay.
  The states out of the row are compared one by one, each with its limit: "Ayudantes 0/3" (140x28 at
  (732, 790), 3.72%, limit 5.2%), "Procesos 1 falló" (150x28 at (964, 790), 4.93%, 6.4%), and with
  their card open Cambios (104x28 at (991, 452), 7.66%, 9.2%) and Procesos (107x28 at (878, 714),
  12.38%, 13.9%). Dark and light; the figure is the higher of the two, all text edges. The open ones
  drawn closed differ on more than 82% and fail. The ring at 52% and 61% is checked point by point,
  as in the box: its arc, its track and its colour. Gap: the board draws the plan's bars in
  "Tareas 2/7" only among the states, not in its own row; the app follows the row.
- **Subagents board** (2027-01-02, #39, a helper's panel in the `activity` scene, 259x420 at
  (1014, 83), dark and light). Measured 4.72% dark and 3.92% light, so the limit is 6.2%. What is
  left is text edges, the frame of the animated mark, and the state line and the steps, whose text
  sits 1 px higher than in the board. Shifted 8 px it differs on 15.08% and fails. Masked:
  "Detener" (nothing in ACP stops one helper) and what each step acts on, which the board sets in
  mono beside the verb and the agent sends in one title. "Detalles" is under the crop and is not
  drawn: no source reports model or tokens per helper.
- **Toasts board** (2026-12-13, #10, the copy and the agent toasts, 360x132 at
  (900, 598), dark only: the board has one view; the app's stack is shot on its
  own with reduced motion, so the fade is not caught half way). Measured 7.05%,
  all text edges, so the limit is 8.5%: text is most of this small crop, so the
  margin is narrower than on the other boards. Shifted 8 px it differs on 9.91%
  and fails. Masked: the gap between the toasts (the board's terminal shows
  through), the word "builder" (the board sets it in mono inside the title), the
  copy toast's check mark and both close crosses (the board draws strokes, the app
  glyphs). The water toast is built (#26) but not compared: it has no render in this check.
- **Review board** (2026-12-10, #6, the diff panel and the aside, 1002x772 at
  (272, 42), dark and light, shot in tiles; the board's sidebar is not drawn).
  Measured 4.15% dark and 4.50% light, so the limit is 6%. Masked: the aside from
  its file list to the comments (the board groups files as Preparados / Sin
  preparar / Sin seguimiento, core has no staged split, so the lists below sit 22
  px higher) and the editor's footer text (the board's box is a new comment:
  "añadir"; the fixture edits a saved one: "guardar"). The send button is dimmed
  while the agent works; the board draws it enabled. What is left is text edges.
  Shifted 8 px it differs on 10.83% and fails.
- **Palette and Leader boards** (2026-12-10, #8, shot at 1280x820 in tiles, on black:
  the workspace behind is not drawn). Compared on the dialog or the island only, no
  annotation badges to mask. Aligned to the pixel (best offset 0,0 at 1 px steps);
  what is left is text edges: Palette parts 2.61% (search row, chips, first group)
  and 3.50% (last group, footer), `PALETTE_DIFF_RATIO` = 4%; Leader root 4.19%,
  agents 3.05%, `LEADER_DIFF_RATIO` = 5% (small 12 px text and key caps over a small
  area). Negatives: the palette 24 px right differs on 5.40% and 6.46%, the root
  island 8 px right on 8.65%, the agents level against the root board on 11.09%; all
  fail. The Palette board lists its seven rows in a hand-made order that the fuzzy
  ranking does not give, so the middle rows are not compared; the scene keeps the
  board's seven actions, all enabled, and the Leader scene draws every cell enabled
  (`island_of`): the real gates grey the actions that wait for aval 0.7 or other issues.
- **AppLife board** (2026-12-13, #37, the title-bar update button in its three
  states, dark and light; crops of 108x30, 150x30 and 190x30 on the 1440x2532
  sheet). The board draws the button inside a 326 px bar with other icons, so
  the button alone is shot on the bar's background and slid over the board to
  find its offset (best at 1 px steps: x 490, 796, 1110; y 235). Measured
  10.3-13.2%, all of it text and ring edges on a small area, so
  `PILL_DIFF_RATIO` = 15%. The "Actualizar" button against the restart crop
  differs on 24.02% and fails. The dialogs of the board (quit 560 px, close and
  restart 440 px) are not compared: `DialogView` is 520 px wide as the Modals
  board draws it, so no crop matches.
- **Motion board** (2026-12-13, #25, the two static LED cards, `done` and `error`, dark
  and light; one crop of 312x72 at (1012, 216) of the 1440x1240 sheet, the gap between
  the cards masked). Found by sliding the Led board's shot over the sheet; the LED sits
  on the card's own panel colour, not on the Led board's white page. Both themes pass
  at the 1.5% limit; the LEDs 8 px right differ on 24.24% and fail. Not shot: the four moving LED cards
  (idle, thinking, tool, waiting), the token loops and the dot field, which are
  mid-animation when the board is shot; they are covered by `led_frame_*` and
  `dots` tests instead.

- **Onboarding board** (2026-12-13, #24): not compared. A probe shot the app's panel
  (720x580 at (480, 120) of the 1280x820 sheet) for `core`, `theme` and `space`, dark and
  light: 6.3% to 7.7% of pixels differ on `core` and `space`, 15% to 17% on `theme`. The
  board draws what the view does not yet: step dots joined by dotted links, a lead
  paragraph under each title, boxed check rows with icons, theme preview cards, the leader
  island and folder icons. A limit loose enough to pass would prove nothing, so there is no
  case; `onboarding_flow`, `onboarding_checks` and `onboarding_copy` cover behaviour and text.
  Copy checked against the boards: the version row, the status line, "aval necesita
  actualizarse" and "No se puede conectar con aval." (CoreStates and `design/copy.md`).
  Not drawn on any board, so unverified against one: the not-found, unreadable and refused
  failure lines.

## Dependencies

All versions checked 2026-12-08 on crates.io, unless a docs source is named.

| Crate | Version checked | Why | Notes |
| --- | --- | --- | --- |
| `gpui` | 0.2.2 on crates.io, last published 2025-10-22 | The UI framework (ADR 0011 in aval). | The crate is stale. `gpui-pre` 0.3.16 (2026-12-07) is the pre-release line that `gpui-kit` 0.13.0 uses. `#[gpui::test]` is documented on docs.rs (Context7, `/websites/rs_gpui`). |
| `gpui-kit` | 0.13.0 (2026-12-07), Apache-2.0 | Components the Components board maps to. | Depends on `gpui-pre =0.3.16` (optional, default) and `gpui-fast ^0.1.22` (optional). Features include `test-support` and `inspector`. |
| `gpui-component` | 0.13.0 (2026-12-07) | Pulled in by `gpui-kit`'s default `component` feature. | Same repository as `gpui-kit`. |
| `alacritty_terminal` | 0.26.0 (2026-04-06), MSRV 1.85.0, Apache-2.0 | Terminal emulation, confirmed by spike #3 (ADR 0003). | gentle-shell-gpui ships it. |
| `serde` | 1.0.229 | Settings, state and protocol types. | |
| `serde_json` | 1.0.157, in `Cargo.lock` (2026-12-10) | `tokens.json` and the protocol types. | Already in the lock through GPUI. The spike's socket client used it. |
| `base64` | 0.23.1 (2026-12-10) | `[]byte` fields of the protocol (`data`, `tail`). | `STANDARD` engine through `base64::Engine`. |
| `libc` | 0.2.191 (2026-12-10) | `setsid` in `pre_exec` when the client starts core detached. | Used by `protocol` only. |
| `toml` | 1.2.3+spec-1.1.0 | Settings and keymap files. | Features `std`, `parse`, `serde`, `display` (default features off). `desktop.toml` is parsed into a `toml::Table`, read as `Settings` with `Deserialize`, and written back with `Table`'s `Display` after the typed values are laid over it. |
| `tracing` | 0.1.44 | Logging macros. | |
| `tracing-subscriber` | 0.3.23 | `fmt` layer and `EnvFilter`. | `EnvFilter::builder().with_env_var(..).try_from_env()` and `with_default_directive` confirmed on docs.rs (Context7, `/websites/rs_tracing-subscriber`). |
| `image` | 0.25.10, in `Cargo.lock` (2026-12-10) | Reads and compares PNGs in the visual check. | A dev-dependency of `app`, default features off, `png` only. Already in the lock through GPUI. |
| `tempfile` | 3.27.0 | Temp directories for the fake server and for atomic writes in tests. | A dev-dependency. |

### The GPUI pin

Settled by [ADR 0003](adr/0003-gpui-pin-and-terminal-from-spike.md): `gpui-pre =0.3.16` and `gpui-pre-platform
=0.3.16` (features `font-kit`, `runtime_shaders`), Rust 1.100.0, and
`alacritty_terminal =0.26.0` (Apache-2.0). On Linux the workspace also turns on
`wayland` and `x11`; #30 settled the Linux packages (see [CI](#ci)).
`gpui-kit` 0.13.0 depends on the same `gpui-pre`, and nothing builds it yet.
The visual thresholds stay open. The spike recorded:

1. The exact versions of `gpui`, `gpui-kit` and `gpui-component` (or the git
   revision), and the lock file that holds them.
2. The Rust version that builds them, and the `rust-toolchain.toml` that
   follows.
3. The Linux packages that build them in CI.
4. Whether `VisualTestAppContext` and `capture_screenshot` exist in that
   revision, and the two thresholds of the visual check.
5. The GPUI calls the benchmark harness uses.
6. The terminal library and its licence (ADR 0001).

After the spike, a version changes one dependency at a time, with the tests
run after each change.
