# Kanban: task cards from core runs (#233)

Task cards take their terminal and test count from core `runs.ls`; the run
files stay as the fallback for older cores.

## Design

- `tasks::load` reuses its connection: when `hello.methods` lists `runs.ls`
  (`hub::serves`) it calls it, else it reads `runs(dir)` from disk.
- `RunRef` gains `tests: Option<Tests>` (disk: `None`); the newest run on the
  task's branch wins (`runs.ls` is oldest first).
- `Task.tests` feeds `CardView.tests`; the card shows `passed/total`.

## Tasks

- [ ] **T1** core: `RunRef.tests`, `Task.tests`, `CardView.tests` + test
- [ ] **T2** app: `load` uses `runs.ls`, card shows the count + host cases

## Out of scope

Live `run.changed` on the board; plan view nits (#232).
