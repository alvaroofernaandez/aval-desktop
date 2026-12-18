# Settings: Sonidos switch through notify.get / notify.set (#224)

Issue #224, size `m`. One PR.

## Goal

Settings > Avisos "Sonidos" reads and writes core's notify settings over the
socket instead of showing a disabled copy of the file on disk.

## Facts read before planning

- main has no `Hello.methods` (it is in PR #223, `feat/hub-06-core-cards`). I add
  only that field here (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`
  plus the two `Hello {}` literals in `client.rs`); the same hunk in #223 is a
  trivial conflict, same text.
- Every call opens its own `Connection` (as hub reads and review do), so the
  gate reads `hello().methods` on the connection that then calls.
- The dialog gets the socket from the frame (`review_socket`), never from the
  environment, so tests that open Settings never touch a real core.
- The Sonidos row is the one `Control::Switch` with no `picks`; the dialog
  toggles it through core. The board's row list does not change.
- The footer "Sonidos apagados/activados" is `FrameView.sounds`; a successful
  set updates it through a `SettingsEvent`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| `NotifyGet` / `NotifySet` requests, `conn.call(&..)` | how every other method is called | `notify_get()` helpers on `Connection` |
| Unsupported or unreachable core: today's disabled switch from disk | the issue's gating | hiding the row |
| Switch shows the last result, no optimistic flip | a failed set then needs no revert | local flip then undo |

## Tasks

1. Plan and deck. `docs(plan): settings sounds switch`.
2. RED `crates/protocol/tests/notify.rs` (decode with and without `dnd`, encode
   `dnd: null`, `Hello.methods`, both calls through a fake core). GREEN
   `NotifySettings`, requests, `Hello.methods`.
3. RED host cases (toggle sends one set with the get result flipped; no
   `notify.set` in methods: disabled and no notify call; get `bad_request`:
   disabled and hint; set fails: previous value and hint; footer follows).
   GREEN `settings/sounds.rs`, dialog, `sections.rs`, frame wiring, i18n.

Gates: fmt, clippy -D warnings, test --workspace, test --test visual, check-docs.
