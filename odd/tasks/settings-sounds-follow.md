# Settings Sonidos switch follows notify.changed (#227)

Depends on #226 (`notify.get` / `notify.set`, the switch).

## Steps

1. Protocol (RED then GREEN): `Event::NotifyChanged { notify }` and
   `Hello.events`, tests in `crates/protocol/tests/notify.rs`.
2. App (RED then GREEN): `sounds::read` subscribes (`terminals: ["-"]`) before
   `notify.get` on the same connection when `hello.events` lists
   `notify.changed`, and hands back the event stream; the dialog applies each
   event to the switch. Host cases in `crates/app/tests/cases/sounds.rs`.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Subscribe on the read connection, before `notify.get` | No second connection, no gap between get and subscribe | A separate watch connection |
| An event while `saving` updates the shown value, `saving` stays until the set returns | One set in flight; the set result wins | Dropping the event |
| No `notify.changed` in `hello.events`: no subscribe | Core would refuse or never send | Probing by calling |
