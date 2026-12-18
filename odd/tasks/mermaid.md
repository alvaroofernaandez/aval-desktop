# Mermaid diagrams (#18)

Issue #18: a Mermaid block found in a Markdown document is drawn by the app
itself, in monochrome with theme tokens. No webview, no network, no renderer
downloaded or bundled, no new dependency.

## Facts read before planning (2026-12-18, main at `dc3d154`)

- Already merged: parser (#187), layered layout (#190) and the
  `DiagramView` with `s`, `y`, the 1 s reload and the `panels.mermaid.*` keys
  in both `es.toml` and `en.toml` (#192). #192 says `Refs #18`: the view is not
  mounted anywhere, so no person can open it. That is what is left.
- A terminal `path:line` link click (#16) opens the file with
  `editor.command` (`features/terminal/links.rs::open`). The plan view (#11) is
  the model for a read-only file view drawn beside the panes
  (`frame/plan.rs::Slot::panel`).
- The board's footer has "Intro · abre el archivo en un panel nuevo". The app
  has no editor pane: the file opens with `editor.command`, as a link does.
- `design/out/` has no `Mermaid/` folder (also not in the main checkout), so
  there is no reference PNG for a visual case.

## Size and split

About 450 changed lines, two chained PRs (aval-work-units):

- **4 `feat/mermaid-04-keys`** (base `main`): core
  `panels::is_diagram_doc(path, text)` (a `.md`/`.markdown` file with at least
  one fenced `mermaid` block); `DiagramView` emits `DiagramEvent::Close` on Esc
  and `DiagramEvent::Edit { path, line }` on Enter (line = first block's first
  line); footer hint with the Enter key. Keys in es and en.
- **5 `feat/mermaid-05-mount`** (base PR 4, `Closes #18`): a link click on such
  a file raises `TerminalEvent::Diagram(path)` instead of starting the editor
  (routing is a pure `links::route`); the frame mounts the view beside the
  panes, focuses it, opens the editor on `Edit`, drops it on `Close`; another
  diagram link replaces it.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Open from a terminal link to a Markdown file with a Mermaid block | Agents print `docs/x.md:14`; no file picker exists | A new palette action with a file picker |
| Enter opens the file with `editor.command` | No editor pane in the app; same as a link click | Spawning an editor in a new pane |
| Copy "abre el archivo en el editor" | Says what Enter really does | The board's "en un panel nuevo" |
| Files over 1 MiB go to the editor, unread | A click never reads a huge file on the UI thread | Reading any size |
| Panel beside the panes, like the plan | Reuses a shape the frame has | An overlay over the panes |

## Steps

PR 4: RED `a_markdown_file_with_a_mermaid_block_is_a_diagram_doc` (core), then
`esc_closes_and_enter_edits_at_the_block` (window case in `tests/mermaid.rs`).
PR 5: RED `a_link_to_a_diagram_doc_routes_to_the_panel` (`tests/links.rs`),
then the host case `a_diagram_link_opens_the_panel_beside_the_panes`.

## Gates (exit 0 before every push)

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `scripts/check-docs.sh`.

## Not in scope

Other diagram types, zoom, pan, export, editing, Markdown prose rendering, a
visual case (no reference PNG).
