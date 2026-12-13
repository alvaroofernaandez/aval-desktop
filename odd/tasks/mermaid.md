# Mermaid diagrams (#18)

Issue #18: a Mermaid block found in a Markdown document is drawn by the app
itself, in monochrome with theme tokens. No webview, no network, no renderer
downloaded or bundled, no new dependency.

## Facts read before planning

- The issue (board `Mermaid.dc.html`) overrides the old "renderer downloaded
  on demand": native GPUI strokes. The crates.io candidates render SVG, so none
  is added. Cargo.lock needs nothing new.
- There is no document panel in the app yet (no `features/panels`, no
  `core/src/panels.rs`). The view is therefore a self-contained mountable view
  fed with a file path, as the review view was; wiring it into the frame is not
  part of this issue (conflict hotspot `frame.rs`).
- `s` and `y` are bare letters: they act only inside this view when it has
  focus, never in a terminal, so they are not entries of `ACTIONS` (those are
  global chords). The mapping lives in core as a pure function.

## Size and split

About 1100 changed lines, three chained PRs (aval-work-units):

- **1 `feat/mermaid-01-parser`:** `crates/core/src/panels.rs`: `Graph` model,
  fenced `mermaid` block extraction from Markdown (with line range), flowchart
  parser (TD/TB/LR/RL; rectangle, rounded, decision; `-->`, `---`, `-.->`,
  `==>`; optional labels), `Unsupported` and `Syntax` outcomes.
- **2 `feat/mermaid-02-layout`:** layered layout in `panels.rs`: rank by
  longest path (cycles broken), order within a rank, positions per direction.
- **3 `feat/mermaid-03-view`:** `crates/app/src/features/panels/`: strokes
  drawing, `s` toggles code, `y` copies, reload when the file changes (text
  compared each second), copy in `es.toml`, unsupported/syntax note with the code
  as text. No board-comparison case: `design/out/` has no Mermaid reference PNG.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Own parser and layout, no crate | Issue rules out SVG renderers | `mermaid-rs-renderer`, `merman` |
| Outcome enum, never `Err` to the UI | No error dialog, just a note | Propagating errors |
| Longest-path ranks, cycles broken by DFS back edges | Small, deterministic | Full Sugiyama |
| Reload by polling the file text each second | No watcher dependency | `notify` crate |
| Bare keys handled in the view, pure map in core | Never steal terminal keys | New global chords |

## Steps

Per PR: RED (a test failing on its assertion), GREEN, refactor, gates, push,
`gh pr create` as a spec. First RED: `parses_flowchart_nodes_and_labelled_edges`.
Then `unsupported_type_is_reported_not_raised`, `syntax_error_is_reported`,
`layout_places_lr_left_to_right`, `s_toggles_code`, `y_copies_source`.

## Gates (exit 0 before every push)

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Not in scope

Other diagram types, zoom, pan, export, editing, wiring into the frame.
