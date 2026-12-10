# Benchmark harness kept after the spike (#33)

Issue: #33 (size `m`). Spec: the issue body, ADR 0003, `spike/src/bench.rs`.

## Goal

The spike's measurements live on as
`cargo run --release -p aval-desktop --example bench -- <scenario>`, write a
fixed JSON file per scenario and are recorded in `docs/bench.md`; `spike/` is
deleted.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure stats, report and scenario names in `crates/app/src/bench/`; the GPUI harness (terminal view, screen, keys, scenarios) in `crates/app/examples/bench/` | The spike view has colour literals; product code gets none before #9, and #4 builds the real terminal view | Porting the view into `src/features/terminal/` |
| Move the spike files with `git mv` and edit them | Review sees the change, not 1 500 new lines | Rewriting the view |
| Core through the #31 `Connection` (`run`, `send`, `kill`, `subscribe`) | The client exists now; the issue allows the spike client only until then | Porting `spike/src/client.rs` |
| `samples` is the sample count; extra numbers (fps, dropped frames, MiB/s) go under `extra` | The fixed fields stay comparable across scenarios | One schema per scenario |
| `launch`: the harness starts itself 10 times with `launch-once`; each sample is spawn to the end of the first paint | One process start per sample; no clock shared across processes needed | Timing from `main` inside one process |
| `commit`, `date`, `machine` from `git`, `date -u`, `sysctl`/`sw_vers` (macOS) or `uname` | Same as the spike; no new dependency | A date crate |

## Tasks

One PR, branch `test/bench-harness`, base `main`.

1. **Plan and deck.** This file and `docs/decks/bench-harness.pdf`.
2. **Stats and report** (`src/bench/stats.rs`, `tests/bench_stats.rs`).
   RED first: p50, p95, p99, max over a fixed sample list (nearest rank),
   none for an empty list, dropped-frame count; `Report` serializes
   `scenario`, `commit`, `date`, `machine`, `unit`, `samples`, `p50`, `p95`,
   `p99`, `max`, `extra`.
3. **Scenario names** (`src/bench/mod.rs`). RED first: `key-to-paint`,
   `flood`, `launch` parse; `palette-500` and `diff-2000` give an error that
   names #8 and #6; anything else gives the usage line.
4. **Harness port.** `git mv` spike `view.rs`, `screen.rs`, `keys.rs`,
   `bench.rs` into `examples/bench/`; wire terminals through the #31 client;
   each scenario writes `target/bench/<scenario>.json`. Delete `spike/` and
   the `exclude` line. `alacritty_terminal` =0.26.0 and `futures` become
   dev-dependencies of `crates/app`.
5. **Run and record.** Run the three scenarios on macOS (release) and write
   `docs/bench.md`: date, commit, machine, numbers per scenario.
6. **Result.** fmt, clippy, tests, check-docs; fill the Result below.

## Acceptance (from the issue)

- Each of `key-to-paint`, `flood`, `launch` writes valid JSON with every field.
- `palette-500` and `diff-2000` exit non-zero and name the issue they wait for.
- `docs/bench.md` has one row per scenario run on macOS with date and commit.
- `spike/` is gone; `cargo build --workspace` passes.
- `key-to-paint` p95 stays under 16 ms (ADR 0003).

## Result

Tasks 1-6 done on 2026-12-10, branch `test/bench-harness`: 36ce3ba, b9a4bc8,
ad63034, 82b0e6b.

- RED first: `tests/bench_stats.rs` 5 failed on assertions, then 5 passed.
- `palette-500` and `diff-2000` exit 2 and name #8 and #6; an unknown name
  prints the usage line and exits 2.
- macOS runs at ad63034 (M4, release, window active), in `docs/bench.md`:
  `launch` p50 155.7 ms, `key-to-paint` p95 6.4 ms (target under 16 ms),
  `flood` 0 dropped frames, 162 fps.
- At the head: `cargo fmt --all --check` exit 0; `cargo clippy --workspace
  --all-targets -- -D warnings` exit 0; `cargo test --workspace` 97 passed,
  0 failed, 0 ignored (11 of them the spike's screen and key tests, now run
  through `[[example]] test = true`); `scripts/check-docs.sh` exit 0.
- Dropped from the spike bench: the 100 MB `cat` and the idle RSS with 8
  terminals; the issue keeps three scenarios. `flood` still records peak RSS.
- Found: in core v0.6.0 `usage` took 14.3 s on this machine (`ls`, `agents`
  and `focus` under 0.2 ms). The #31 startup recipe waits on it before
  `Ready`, so the app would wait 14 s for core. The bench skips the recipe
  when core answers `hello`. The local `aval dev` core (2026-12-07) has no
  `usage` at all, so the recipe fails with `bad_request` and `establish`
  retries forever without saying why.

## Risks

- The bench window must be key to give real numbers (ADR 0003): run it from a
  launched terminal with the window in front, not from a background shell.
- Docs that point at `spike/` (ADR 0003, decks) are historical; links to
  deleted files must not break `scripts/check-docs.sh`.
