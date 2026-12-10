# 0003. Pin gpui-pre 0.3.16 and alacritty_terminal 0.26.0, from spike #3

Status: accepted (2026-12-10)

## Context

[ADR 0001](0001-gpui-app-in-three-crates.md) adopted Rust and GPUI and left
six build items open until a running app could settle them
([docs/build.md](../build.md), "The GPUI pin is open"). Spike
[#3](https://github.com/alvaroofernaandez/aval-desktop/issues/3) built a
throwaway app in `spike/`. It is a GPUI window over one real core terminal,
connected through the unix socket of
[ADR 0002](0002-core-over-its-unix-socket.md). The app types into the terminal,
resizes it and scrolls back. It also measures itself with
`cargo run --release -- bench`.

Go criterion of #3: p95 key-to-paint under 16 ms on macOS, and no dropped
frames with `yes` for 10 s.

### Measurements

The machine was a Mac16,1 (Apple M4) on macOS 26.5.1, running on AC power. The
build was release, from commit d7f5d1c. The bench ran three times as a minimal
`.app` started with `open -W -n --stdout <json> SpikeBench.app --args bench`.
In every run the window was key (`window_active: true`). The table gives the
median of the three runs. The per-run numbers are in
`odd/tasks/spike-terminal.md`.

| Measure | Median |
| --- | --- |
| key-to-paint p50 / p95 / p99 (ms), 1000 keys into `cat` | 3.96 / 6.70 / 9.55 |
| `yes` for 10 s: draws per second | 175.5 |
| `yes` for 10 s: frame gaps over 33.3 ms | 0 (run 1: 3, runs 2 and 3: 0) |
| `yes` for 10 s: layout p95 (ms) | 1.67 |
| `cat` of a 100 MB file (MiB/s) | 62.8 |
| idle RSS with 1 terminal / 8 terminals (MiB) | 96.3 / 211.2 |
| binary size (MiB) | 10.9 |

- Key-to-paint starts in the `KeyDownEvent` handler, reached through
  `Window::dispatch_keystroke`. It ends when the canvas paint closure of the
  first frame showing the echo has run. GPU present is not included.
- Key to echo received from core is p50 0.2 ms, so core is not the cost.
- A bare binary started from a shell never becomes the key window. GPUI then
  caps it at 30 fps (`WindowOptions::inactive_frame_interval`, default
  33.3 ms). On macOS 14 and later, the frame source is a demand-driven
  `CADisplayLink` that pauses while the window is not visible or not active.
  Measured that way, the key-to-paint p95 was 25 ms. A bench therefore runs as
  a launched app.

## Decision

**Go.** The p95 key-to-paint is 6.70 ms, against a limit of 16 ms. The median
run drops no frame under `yes` for 10 s. Run 1 had 3 gaps over 33.3 ms, and
they are recorded here.

The six items of docs/build.md:

1. **Versions and lock.** `gpui = { package = "gpui-pre", version = "=0.3.16" }`
   and `gpui_platform = { package = "gpui-pre-platform", version = "=0.3.16" }`,
   held by `spike/Cargo.lock`. This is the `gpui-pre` line that `gpui-kit`
   0.13.0 depends on. The spike did not build `gpui-kit`; #30 adds it and
   builds it first. `=0.3.11` was not needed.
2. **Rust and toolchain.** Rust 1.100.0, in `rust-toolchain.toml` at the
   repository root. `gpui-pre` 0.3.16 does not build on 1.97.1, because it
   uses `drop_guard` and `trim_prefix_suffix`, which were unstable there.
   `gpui-pre`, `gpui-pre-platform` and `gpui-kit` are all edition 2024, so the
   workspace uses edition 2024 and `resolver = "3"`.
3. **Linux packages.** Not settled: the spike did not build on Linux. The
   first Linux CI run of #30 trims Zed's list.
4. **Visual check.** `VisualTestAppContext` and its
   `capture_screenshot(window) -> Result<RgbaImage>` exist in 0.3.16
   (`src/app/visual_test_context.rs`). They are gated by
   `cfg(all(target_os = "macos", any(test, feature = "test-support")))`. The
   two thresholds, 16/255 and 1.5%, were not calibrated: the spike has no
   Workspace view. The first screen issue calibrates them.
5. **Bench calls.** Key injection uses
   `cx.update_window(handle.into(), |_, window, cx| window.dispatch_keystroke(Keystroke::parse(..)?, cx))`.
   Calling it inside `WindowHandle::update` on the root view panics, because
   the view is already being updated. Frame end is the paint closure of a
   `canvas` element. The window uses `inactive_frame_interval: None`.
6. **Terminal library.** `alacritty_terminal =0.26.0`, Apache-2.0
   (compatible with MIT), MSRV 1.85, published 2026-04-06. It is fed with
   `vte::ansi::Processor::advance` off the UI thread.

Also settled:

- **Shaders.** `gpui-pre-platform` builds Metal shaders with `xcrun metal`,
  which needs Xcode. The `runtime_shaders` feature compiles them at startup
  instead, and is the default until release bundles are built with Xcode.
- **Fonts.** `window.text_system().add_fonts(Vec<Cow<'static, [u8]>>)`
  exists. The spike used the system Menlo and loaded no font.
- **Appearance.** `cx.window_appearance()`, `window.appearance()` and
  `observe_window_appearance` exist.
- **Motion.** `Animation { duration, easing: Rc<dyn Fn(f32) -> f32>, .. }`
  with `with_animation`.
  - `ease_in_out` and `ease_out_quint()` exist.
  - The Motion board's `cubic-bezier(.22,1,.36,1)` and
    `cubic-bezier(.34,1.3,.64,1)` have no built-in. They are written as easing
    closures.
- **Replay cut.** Core replays the last 256 KiB of a terminal, cut by byte
  count (`internal/core/api/replay_unix.go`, `snapshot`). Observed: the replay
  of a terminal that printed 810 000 bytes began at seq 547856, between `\r`
  and `\n`. The emulator drops the lead-in up to the first newline or escape
  when the first output has `seq > 0`.
- **PTY size.** Core starts the PTY at 0×0 on macOS. Sending
  `stty cols C rows R` through `send` resizes it: `stty size` then printed
  `21 89`. This works only while a shell sits at its prompt, and the line is
  echoed into the scrollback. Production resize waits for core's resize
  method (G2, aval#410).

### 2026-12-10: visual thresholds calibrated

#9 calibrated the visual check on the Led board (`docs/build.md`, Visual
check): a pixel differs above 24 of 255 (dot edges differed by up to 19), and
a view fails above 1.5% of differing pixels. 16/255 failed the light LED on
edge pixels alone (1.52%).

## Rejected alternatives

- **`gpui-pre =0.3.11` with `gpui-kit` 0.9.0** (gentle-shell-gpui's pin).
  0.3.16 built and met the criterion, and it is the line `gpui-kit` 0.13.0
  tracks.
- **Measuring with a bare binary from a shell.** The window is not key, so the
  numbers measure GPUI's inactive throttle, not the app.
- **Xcode-compiled shaders now.** They need Xcode on every developer machine
  and in CI. Runtime shaders cost startup time, which `launch` will measure.

## Consequences

- #30 creates the workspace on this pin, toolchain and edition. It excludes
  `spike/`, which #33 deletes when the kept bench harness lands.
- The bench harness of #33 starts the app through LaunchServices on macOS, and
  records `window_active` in its JSON.
- Not run:
  - the Linux and Windows builds;
  - the Herdr comparison, whose method is the same machine, the same terminal
    size, the same `yes` and `cat` workloads, and key-to-paint read from a
    screen recording;
  - key-to-paint during the flood.

  These stay open in #3 and #33.
- The amendment to aval ADR 0011 with this go and these numbers is a separate
  aval PR.
