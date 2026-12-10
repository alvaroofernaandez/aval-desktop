# Decision queue visual limit survives runner variance

Part of #36.

## Goal

`decisions::queue-light` and `queue-dark` stop failing on the macOS runner when the
same code renders with a different text-edge ratio.

## Root cause

- Main's `check` job failed on `DecisionQueue/light: 4.59% (limit 4.0%)` in the runs
  of PR #121 and #118.
- Bisect: the queue renders identically at #111 (`ef7058e`) and at main + #121
  locally (3.26% dark, 2.85% light, both commits). Nothing in #112-#119 touches the
  queue view, theme tokens or the capture path (diff reviewed).
- CI on main + #121 with the limit forced to 0.01% (branch `diag/queue-main`) printed
  2.85% light and 3.92% dark; on #115 (`diag/queue-115`) 2.85% light and 3.26% dark.
  Same code, different runner, different dark ratio: the ratio varies with the runner.
- The diff image is text edges only (calibrated limit 4% sat 0.1 point above the
  3.92% dark the runner can give).

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Queue limit 4% to 6% | Seen 2.85-4.59%; text edges only | 9%: would hide more of a slip |
| Keep the 8 px shift negative | Shifted queue differs on 15.86%, still fails at 6% | Dropping it |
| No app change | Render identical at #111 and now | Guessing a token regression |

## Steps

1. Raise `QUEUE_DIFF_RATIO` to 0.06 and document the measurements in docs/build.md.
2. Run `cargo test -p aval-desktop --test visual decisions` and `scripts/check-docs.sh`.

No failing test can be written locally: the failure only reproduces on some runners.
