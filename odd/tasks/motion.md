# Subtle motion that honours reduce motion (#25)

Issue #25. The motion tokens (`theme/motion.rs`) and the LED cells
(`theme/led.rs`) exist from #9, but nothing is driven by one clock, the reduce
flag is only set once at start, the dot field is missing and no test stops a
duration literal from creeping in. This plan adds what is missing. Branch
`feat/motion` on `main`.

## Goal

Every animation reads the motion tokens, `motion.reduce`, `motion.fades`,
`motion.cursor_blink` and `motion.logo_animation` act live and persist, the LED
and the dot field are drawn from one shared clock that runs only while
something animated is on screen, and idle CPU does not move.

## Facts read before planning

- `should_reduce(setting, os)` already lives in the app
  (`theme/motion.rs:85`); the issue puts the pure resolver in
  `crates/core/src/settings.rs` as `reduce_motion`. The app's copy goes.
- `cx.set_reduce_motion` is called once in `window.rs:82`; a change in Settings
  does not reach it. `SettingsEvent::Changed` (`frame.rs`) only copies theme and
  notifications.
- The only animators today: the toast enter (`inbox/toast.rs`, a literal
  `ENTER_MS = 120`) and one `with_animation` per lit LED cell
  (`theme/led.rs`), each asking GPUI for frames on its own.
- `Led.dc.html`: idle blinks the 3 cursor cells (1 s), thinking is a diagonal
  wave (1.2 s, `(col + row) x 70 ms`), tool fills in reading order (1.6 s,
  55 ms per lit cell), waiting pulses warn (1.4 s), done and error are static.
- `Motion.dc.html` `av-sweep`: a band 40 % of the field tall, transparent to
  `.55` (dark) or `.45` (light) to transparent, moves from `120 %` to `-120 %`
  of the free height in 4 s, masked by an 8 px dot pattern; the dots are
  `.08`. Hidden under reduced motion.
- The terminal paints a solid cursor today; there is no blink. Animations in
  the terminal content are out of scope of the issue.
- There is no animated logo before the intro of #24; `logo_animation` is read
  there.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `led_frame(state, t_ms, reduce)` is pure; the view paints one frame per tick | one test per state, one clock | 99 `with_animation` per LED |
| The clock is a pure `ClockState` plus a thin entity | "stops when nothing is visible" is testable with time passed in | A timer inside each view |
| An element keeps the clock alive by touching it on every render; two ticks with no touch stop it | GPUI has no "is visible" hook; a view that is not drawn is not rendered | Counting mounts and unmounts by hand |
| `MotionPrefs` is a GPUI global applied from settings at start and on every change | one place reads `reduce`, `fades`, `cursor_blink`, `logo_animation` | Each view reading the file |
| The toast enter uses a named `FADE` token (120 ms, 8 px) in `motion.rs` | the Toasts board beats the `appear` token (issue); #9 has no `fade` token yet | A literal in the toast |
| `no_duration_literals` scans `Animation::new(` for a number | that is where a motion duration is born; toast lifetimes and debounces stay | Banning every `from_millis` |
| The terminal cursor is not made to blink here | terminal content is out of scope and the terminal view is being edited elsewhere; the pure `caret_on` and the live flag are ready | A blink loop that adds repaints |

## Tasks

1. RED `crates/core/tests/settings.rs::reduce_motion_resolves_system_always_never`.
   GREEN `settings::reduce_motion`; the app calls it and drops `should_reduce`.
   Commit `feat(settings): resolve reduce motion in core`.
2. RED `crates/app/tests/motion.rs`: `clock_stops_when_idle`,
   `reduced_motion_yields_no_running_animation`, `no_duration_literals`
   (plus a case that finds one). GREEN `ClockState`, `MotionPrefs`, `FADE`;
   the toast enter reads `FADE` and honours `fades`. Commit
   `feat(motion): add the shared clock, the reduce flag and the fade token`.
3. RED `crates/app/tests/led.rs::led_frame_*` per state and per reduce. GREEN
   `led_frame`; `led()` paints from the clock. Commit
   `feat(led): draw the LED from one pure frame function`.
4. RED `crates/app/tests/dots.rs`: grid is 11 x 9, the sweep moves from bottom
   to top in 4 s, it is off when reduced or idle. GREEN `theme/dots.rs`.
   Commit `feat(motion): add the dot field and its sweep`.
5. RED `crates/app/tests/host.rs` (or `motion.rs`): changing the settings
   re-applies the prefs and the OS reduce flag. GREEN wiring in `window.rs`
   and `frame.rs`. Commit `feat(motion): apply the motion settings live`.
6. Bench `idle` (`bench::Scenario`, `examples/bench`), docs in `docs/build.md`
   and `docs/bench.md`; visual cases `Motion` and `Led`. Commits
   `feat(bench): add the idle scenario`, `test(visual): compare Motion and Led`.

## Safety

No core call. The clock sleeps with GPUI's background timer and ends when no
element touched it for two ticks; reduced motion never starts it.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`. The idle number needs a GUI session: measured
before and after on this machine, or reported as not measured.
