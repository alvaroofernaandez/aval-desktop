# Usage view with spend and limits (#23)

Core dependency aval#416 is closed: `usage` (7 days) exists. The 5-hour block
and the per-day spend come from the CLI (`aval usage --window 5h --json`,
`aval usage --window 7d --by day --json`); the plan type is `usage.billing` in
the aval config file (`subscription` default, or `api`).

Real output of both commands was captured on this machine (subscription mode):
rows carry `key, messages, input, output, cache_write, cache_read, total` and
`cost_usd?`; `block_5h` is `{active, start, end, remaining_seconds,
share_percent|null}`. The api-mode sample with `cost_usd` is hand-built from
the contract (unverified against a real run).

## Split (chained PRs, each under ~400 changed lines)

1. `feat/usage-01-core`: `core::usage` view model per billing mode, limit
   wording, es-ES number formats, refresh rule (30 s, injected clock), i18n
   keys. Tests: `null_share_percent_is_not_available`,
   `subscription_view_has_no_amounts`, `limit_source_wording`,
   `refresh_not_before_30s`.
2. `feat/usage-02-readers`: `protocol::usage_cli` parses the two CLI outputs and
   reads `usage.billing` from the config file; samples under
   `crates/protocol/tests/fixtures/`. Tests: `usage_5h_sample_parses`,
   `usage_by_day_sample_parses`, `billing_read_from_config_sample`.
3. `feat/usage-03-overlay`: overlay view, fetch off the UI thread, keeps last
   good data on error, opened by the `agent.usage` action (leader `a u`, no
   direct chord, so no shell key is stolen) and the palette. Test:
   `error_keeps_last_data` on the fake core.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Pure view model in core with an injected clock | Refresh rule tested without a clock or window | Timers in the view |
| 7-day per-day rows from `--window 7d --by day` | Matches the 7-day overlay | `--window all` |
| No direct chord, leader `a u` only | A bare letter or a control key would steal terminal input | A new ctrl chord |
| Read billing, never write it | Issue scope: the overlay shows it | A toggle that writes config |

## Not buildable here

Visual check against `design/out/Usage/*.png`: the PNGs are not in the repo and
need the macOS shoot tool. No run against a real core socket from the app.
