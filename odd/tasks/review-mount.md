# Mount the review view in the window (#6)

Issue #6, part 2: the review feature is built and tested against a fake, but
no window shows it. Chained on #144 (`feat/decisions-wire`), which also edits
`workspace/frame.rs`.

## Goal

`review.open` (key, leader `r`, palette) opens the review of the focused pane's
folder over the pane area, through the real `Link`. Core's `review.watch` and
`diff.changed` keep it current with no polling. Esc, or the same key, closes it
and the focus returns to the pane. The bench `diff-2000` measures the opening
and a line move.

## Facts read before planning

- `Gate::Pending` disables `review.open` (`crates/core/src/keys.rs:226`); leader
  `r` is set, the chord is not. `features/review/` has `ReviewView`, `Session`
  (`set_watching`, `tick`, `changed`, `refresh`) and `Link: ReviewCore`.
- `Connection::watch(cwd)` (crates/protocol/src/client.rs) subscribes to no
  terminal, calls `review.watch` and returns a `Watch` with an `events`
  receiver; `Watch::unwatch` sends `review.unwatch` and hangs up.
- `hello` returns only `{version}`: there is no methods list to read
  (`docs/core-contract.md:165`, fixtures `hello.jsonl`). The only way to know a
  core has `review.watch` is to call it: `bad_request` means no watch, so poll.
  This replaces the brief's "check hello's methods".
- `ReviewView` keeps `Esc` for its editor only; with no editor it ignores it.
- Features open one connection per job (`decisions::send`, `calls`). The view
  does the same: a `Link` connection and a watch connection, both to the
  window's socket (`FrameView::core`).
- The bench `diff-2000` returns an error at `crates/app/src/bench/mod.rs:35`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Try `review.watch`, poll only when it is refused | `hello` lists no methods | Reading a methods list that does not exist |
| `Feed` in `features/review/follow.rs`, no GPUI | tested over the fake core by counting requests | Logic inside `frame.rs` |
| The view is the pane area while open, not an overlay | it is a 1002 px board; the sidebar stays | A scrim dialog that hides the sidebar |
| `ReviewView` emits `Close` on Esc; the frame closes it | the frame owns focus and the watch | The view calling the frame |
| `review.open` is `Gate::Open`, chord `cmd-shift-r` | free in the registry; works with no agent in the pane | A new gate |
| Bench over an in-process `ReviewCore` of 2,000 rows | it measures the view, not git or the socket; no terminal to leak | A real repository |

## Tasks

1. RED `crates/core/tests/keys.rs::review_open_is_a_real_action`: `review.open`
   is enabled with no agent, has the chord `cmd-shift-r`, keeps leader `r`.
   GREEN: `Gate::Open` and the chord. Commit `feat(keys): make review.open a real action`.
2. RED `crates/app/tests/review_follow.rs`, over the fake core:
   `a_watched_diff_reports_changes_and_asks_nothing_else` (a `diff.changed`
   reaches the callback; the script allows `hello`, `subscribe`, `review.watch`
   and `review.unwatch` only, so one more request fails `finish()`);
   `a_refused_watch_means_polling`; `dropping_the_feed_unwatches`.
   GREEN `follow::Feed`. Commit `feat(review): follow the diff with review.watch`.
3. RED `crates/app/tests/host.rs::esc_closes_the_review_and_gives_the_focus_back`
   and `review_open_toggles_the_view`: the frame opens a review over a fake core
   (`review.open`), Esc or the key again closes it, the pane has the focus.
   `a_watched_review_does_not_poll`: after the open the fake core sees no
   second `review.diff`. GREEN: `ReviewEvent::Close`, `FrameView` mount in
   `frame/review.rs`, render, 2 s poll only without a watch. Commit
   `feat(workspace): mount the review view`.
4. RED `crates/app/tests/bench_stats.rs`: `diff-2000` parses to
   `Scenario::Diff2000`. GREEN `Scenario::Diff2000`, `examples/bench/diff.rs`
   (open, then move down 200 lines; every sample from the key to the end of the
   paint), `docs/bench.md` row and the measured numbers. Commit
   `feat(bench): add the diff-2000 scenario`.

## Safety

The window adds `review.watch`, `review.unwatch` and the `review.*` calls the
Link already makes. `review.send` stays behind the picker's gate. No terminal
is created by the view or by the bench.

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Result

Done, chained on #144.

- `review.open` is a real action (`cmd-shift-r`, palette entry); the same key or Esc closes the view and the focus goes back to the frame.
- The mounted view follows `review.watch` + `diff.changed`; a core that refuses `review.watch` (`hello` lists no methods, so the refusal is the detection) is polled every 2 s.
- Reads (connect, first diff, agents, refresh) run on the background executor over their own connection; the view's own connection is for the user's writes. Still on the UI thread: adding, editing, deleting and sending comments, and selecting another file.
- `diff-2000` (in-memory 2 000 rows, release, M4): open 59-71 ms (limit 200; one cold run on a loaded machine took 295 ms), move p50 4.7 / p95 7.0 / p99 10.3 ms (limit 16). The bench starts no core terminal, so there is none to kill.
- Checks: fmt, clippy -D warnings, `cargo test --workspace` (71 suites ok, host 34/34), visual 21 passed / 46 skipped, check-docs: all exit 0.
- Not done: refresh on pane focus (only the 2 s timer); `FakeCore` now plays each script on its own thread.
