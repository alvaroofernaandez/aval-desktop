# Agents list, finishing the user-facing gaps (#5)

Audit of issue #5 against main b3da166 (PRs 1 to 5 of `agents.md` are merged
and the panel is mounted: `layout.toggle_right` / `agent.list`, titlebar
button, `frame.rs` `agents_panel`). What the running app still lacks:

| Gap | Criterion | Where |
| --- | --- | --- |
| Core disconnected: rows keep last state, dimmed, age frozen. `Roster::set_offline` exists and is tested but nothing calls it | undrawn state D12 | `frame.rs` `set_workspace` |
| Keyboard: the panel cannot be driven by keys; "Enter or click focuses" holds only for click | "enter and click both call focus" | `features/agents/panel.rs`, `core::agents` |
| Settings "Sonidos" switch is hard-coded off; the issue says it shows the file's value, disabled, with the core explanation | "before G11 the switch is disabled" | `features/settings/sections.rs` |
| Event to repaint p95 under 50 ms was never measured | bench criterion | `crates/app/examples/bench.rs`, `docs/bench.md` |

Not buildable now (reported, not built): model and effort on the row (core
has none, aval#412); footer "main +82 -14" (git panel, #19); sound switch
calling `notify.set` (G11, aval#417 absent); visual match on macOS is the
existing `Agents` case.

## Split

1. `feat/agents-06-offline-keys`: offline dim wiring (`Roster::offline_since`)
   and keyboard selection in the panel (pure `step` in core, enter shows).
2. `feat/agents-07-sounds-bench`: settings switch shows `notify.toml`, disabled;
   bench scenario for event to repaint cost; `docs/bench.md` row.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Offline time kept across rosters by reading `offline_since` of the old one | The link thread sends fresh rosters with no offline mark | Moving the mark into the link thread |
| Keyboard step is pure in core | Tested without GPUI | Logic in the view |
| Bench measures event apply + group build + view-model, not GPU paint | No headless paint timing here; stated in the doc | Claiming a repaint figure |

## Steps

RED test on an assertion, GREEN, refactor; gates before each push.

## Result

- PR 1 (`feat/agents-06-offline-keys`): `Roster::follow_link` + `offline_since`
  wired in `set_workspace`; `Roster::step`; panel takes up, down, enter, esc and
  is focused when opened by key.
- PR 2 (`feat/agents-07-sounds-bench`): the Sonidos switch shows `notify.toml`
  (disabled); bench scenario `agent-event`, p95 5.9 ms on an M4 (limit 50).
- Still not done: model and effort on the row (aval#412), the footer
  "main +82 -14" (#19), `notify.set` (aval#417), the agents tab strip's other tabs.
