# Agent instructions for aval desktop

Read by any coding agent working in this repository (Claude Code loads it
through `CLAUDE.md`).

## Hard rules

- **No code before the toolchain ADR.** The GUI toolchain is chosen in
  `docs/adr/0001-*.md` first.
- **Client of core, never a fork.** aval desktop connects to core's unix
  socket and speaks its versioned JSON-lines protocol (ADR 0002,
  `docs/core-contract.md`). Do not vendor, copy or import aval's Go code.
- **Strict TDD.** RED first: a test that fails on its assertion. Then GREEN
  with the minimum code, then refactor.
- **Commits.** Conventional Commits, one reviewable unit each, with its tests.
  No `Co-Authored-By` or AI attribution.
- **Plan before execution.** Substantial work gets a plan in
  `odd/tasks/<feature>.md` before the first source edit.
- **Docs gate.** `scripts/check-docs.sh` must pass (links resolve, no personal
  data, no external URLs in SVGs); CI runs it as the `docs` workflow.
- **Brand.** Assets in `docs/assets/` follow aval's `.agents/DESIGN.md` and are
  named by content hash. Never hand-pick a new palette.
- **Never push unasked.**

## Output contract

Every report of work states what ran (the exact command, exit code, pass,
fail and skip counts), what did not run and why, and the failing test with the
tail of its output. Never invent evidence.
