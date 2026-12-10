# Settings file, i18n catalog, logging and state (#32)

Issue: #32 (size `l`). Spec: the issue body and `docs/build.md` (Settings,
Strings and i18n, Logs).

## Goal

The desktop reads and saves `desktop.toml` without ever losing a user's file,
looks up every string in a Spanish catalog, logs to a rotated file and
remembers its window in `state.json`.

## Split

The issue splits into three chained PRs. PR 3 (the Settings dialog) needs
the token table of #9 ("this issue adds no colour literal") and the visual
check of #34. Neither exists yet, so this plan runs PR 1 and PR 2 only. PR 3
waits for #9 and #34 and gets its own plan.

| PR | Branch | Base | Tasks |
| --- | --- | --- | --- |
| 1 | `feat/settings-file` | `main` | 1-5 |
| 2 | `feat/settings-state` | PR 1 | 6-7 |
| 3 | later | after #9, #34 | not in this plan |

## Tasks

### PR 1: settings file and catalog (`crates/core`)

1. **Plan and deck.** This file and `docs/decks/settings.pdf`.
2. **Dependency.** `toml` 1.2.3 (features `parse`, `serde`, `display`,
   `std`) and `serde` in `crates/core`; a row in `docs/build.md`.
3. **Settings parse and render** (`settings.rs`). `Settings::default()` holds
   every default of the `docs/build.md` table. `parse(&str)` reads the typed
   struct and the raw `toml::Table`; any deserialize error is an invalid file.
   `render(&Settings, original: &Table) -> String` overlays the typed values on
   the original table, so unknown keys survive. Enums are the documented
   lowercase strings; `water.interval_min` accepts 30, 45, 60, 90 only.
   `terminal.font_size` accepts 9 to 24 (hypothesis, settled at review).
4. **Load and save.** `crates/core` has no I/O (`docs/build.md`, Layout), so
   the decision is pure and the effects live in the app.
   `Loaded::from_text(Option<&str>)` in core: a missing file gives defaults;
   an invalid file gives defaults plus the error, and `Loaded::render`
   returns `None` so nothing saves over it.
   `crates/app/src/features/settings/store.rs`: reads the file, writes a temp
   file in the same folder, then renames it. Nothing is written until a
   setting changes.
5. **i18n** (`i18n.rs`, `i18n/es.toml`). Flat dotted keys, embedded with
   `include_str!`. `t(key)` and `t_with(key, &[(name, value)])`; a missing key
   returns the key and logs a warning. `error_text(code)` maps
   `core.error.<code>`, unknown codes to `core.error.internal`. The catalog
   holds the Settings copy, the CoreStates copy and the 15 error strings.
   Tests: every `t("…")`/`t_with("…")` key in the three crates exists; the 14
   codes plus an unknown one resolve.

### PR 2: state and logging

6. **State** (`crates/core/src/settings.rs`). `State { window {x, y, width,
   height, maximized}, splits: map tab id -> ratio, last_space }`, JSON via
   `serde_json`. Implausible values (non-positive size, ratio outside 0..1)
   fall back to defaults. `Debounce` with an injected `now`: at most one save
   per 2 s after a change, and a final save on quit. Atomic write.
7. **Logging** (`crates/app/src/logging.rs`). `tracing` 0.1.44 and
   `tracing-subscriber` 0.3.23 (`fmt`, `env-filter`), ANSI off, file
   `<state>/aval/desktop/desktop.log`, the previous one renamed to
   `desktop.log.1`. `AVAL_DESKTOP_LOG` in EnvFilter syntax, default `info`; a
   bad value falls back to `info` with a warning. The pure parts (filter,
   rotate) are tested; the subscriber install is wiring.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| PR 3 waits for #9 and #34 | The dialog may not hold colour literals and must pass the visual check | Drawing it now with literals and redoing it |
| Parse twice, overlay typed on raw | The issue says so; keeps unknown keys and comments-free tables simple | A hand-written merge of two typed structs |
| Error copy written now as new copy | The boards draw only the CoreStates strings; copy.md rules apply | Leaving keys without text |
| Paths come from a lookup function, as in `protocol::path` | Tests inject the environment | Reading `std::env` inside the logic |

## Checks per PR

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `scripts/check-docs.sh`

## Result

Tasks 1-7 done on 2026-12-10; PR 3 (the dialog) waits for #9 and #34.

- `feat/settings-file` (tasks 1-5): 814f3b0, f27d943, 23fcd09, 8081c4a.
- `feat/settings-state` (tasks 6-7, chained): 58c1078, f270a40.
- Each task went RED on assertions first: settings 5, store 3, i18n 4,
  state 3, state store 1, logging 5.
- At f270a40: `cargo fmt --all --check` exit 0; `cargo clippy --workspace
  --all-targets -- -D warnings` exit 0; `cargo test --workspace` 81 passed,
  0 failed, 0 ignored; `scripts/check-docs.sh` exit 0.
- Not run: `logging::init` against a real window (no test opens one);
  the error strings are unreviewed new copy.

## Risks

- The 15 error strings are new copy; the owner may reword them at review.
- `terminal.font_size` range 9-24 is a hypothesis from the issue.
