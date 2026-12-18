# Plan view: runs from core (#229)

The plan view reads runs from `runs.ls` and follows `run.changed`, with test
counts; older cores keep the disk reader.

## Design

- The link thread already owns the subscribed connection: after `subscribe`
  it calls `runs.ls` (when `hello.methods` lists it) and forwards `run.changed`
  as `Update::Run`. No new reader thread, no new connection.
- The frame keeps `core_runs: Option<Vec<RunInfo>>`; `None` means disk reader.
- `plan::load` takes a `RunSource` (disk dir or core list).
- `core::plan::Row` carries `tests` of the newest run on the item; the row shows `6/9`.

## Tasks

- [ ] **T1** protocol: `RunInfo`, `RunTests`, `RunsLs`, `Event::RunChanged` + tests
- [ ] **T2** core: `Run.tests`, `Row.tests` + tests
- [ ] **T3** app: link forwards runs, frame keeps them, plan load and view use them + host cases

## Out of scope

Kanban, removing the disk reader, `commit` from core.
