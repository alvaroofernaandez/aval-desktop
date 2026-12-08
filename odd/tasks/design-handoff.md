# Plan: design handoff (save the canvas, ready to build it identically)

Owner request (2026-12-08): "guarda todo y déjalo preparado para escribir código
y hacer ese mismo diseño idéntico igual".

## Goal

The design canvas (artifact `5a9c2954-f128-456a-a323-6a283d7db3a4`, live version
`1796741191-982c`, 66 boards in 11 flows, all copy in Spanish) lives only in the
claude.ai artifact and in `/private/tmp` scratch folders that a reboot clears.
Move its source into this repo, with what an implementer needs to rebuild it
pixel for pixel: the boards, the copy rules, the specs, the tokens, a renderer
that produces reference images, and a guide.

## Out of scope

- App code. AGENTS.md forbids code before the toolchain ADR (`docs/adr/0001-*`,
  issue #1); that decision is the owner's and is asked separately.
- The old generators and one-off fork scripts. The boards are the source of
  truth now: three generators (ModalsDestructive, ReleaseFlow, AppLife) no
  longer reproduce their boards, so they must not be used to regenerate.
  They are kept in the local archive only (below), not in git.
- The canvas runtime (`dc-runtime.js`): it belongs to the artifact type's
  publisher and is not redistributed here.

## Done before this plan

- Local archive of both scratch folders, third-party clones excluded:
  `.agents/design-archive/2026-12-08-session-*.tar.gz` (git-ignored).
- All 67 project files of the live version match the local copy by sha256.

## Tasks (branch `docs/design-handoff` from `main`, one commit each, no push)

1. **Canvas source.** Copy the 66 `*.dc.html` boards and `canvas.json`
   verbatim into `design/canvas/`. Check: sha256 of each equals the live
   `list_files` value. Commit `docs(design): add the canvas source`.
2. **Copy rules and specs.** `design/copy.md` (from PLAIN.md) and
   `design/specs/` (SPEC, SPEC-core, SPEC-more, SPEC-preview, AUDIT-v06), with
   scratch paths rewritten to repo paths. Check: `scripts/check-docs.sh`
   exits 0. Commit `docs(design): add copy rules and board specs`.
3. **Renderer.** `design/tools/render.mjs` renders a board (theme, scene,
   props) to static HTML and resolves `<dc-import>` by rendering the imported
   board with its attributes as props. `design/tools/shoot.mjs` writes one PNG
   per board, theme and scene to `design/out/` (git-ignored) with headless
   Chromium. RED first: `node --test design/tools/` asserts every board
   renders in both themes with no unresolved hole and no `<dc-import>` left.
   Commit `feat(design): render boards to reference images`.
4. **Tokens.** `design/tokens.json`: the UI palette (dark, light), terminal
   palette, fonts, radii and motion, taken from the boards. RED first: a test
   asserts every board that declares a palette matches `tokens.json`.
   Commit `feat(design): extract design tokens and check boards against them`.
5. **Guide.** `design/README.md`: how to read a board (props are states,
   scenes, `$preview` size), the rules to build it identically (tokens only,
   copy verbatim, fonts bundled, motion from the Motion board), how to verify
   (reference PNGs, pixel diff), how to re-sync from the artifact, and what is
   still open (toolchain). `design/boards.md`, generated from `canvas.json` by
   `design/tools/boards.mjs`: flow, step, board, size, scenes and note. Link it
   from the README. Commit `docs(design): handoff guide and board map`.
6. **Bookkeeping.** `scripts/check-docs.sh` and `node --test design/tools/`
   pass; `aval notes add next` for the toolchain question; Engram.

## Risks

- The renderer is not the canvas runtime: no animation, no interaction. The
  PNGs are a static reference per scene; motion is specified by the Motion
  board and the canvas itself.
- Boards load Inter and JetBrains Mono from Google Fonts; the shoot needs the
  network, and the app must bundle both fonts (both OFL).

## Result (2026-12-08)

All six tasks done; commits on `docs/design-handoff`, not pushed.
`node --test design/tools/`: 9 tests, 9 pass. `scripts/check-docs.sh`: exit 0.
The 67 files in `design/canvas/` match the live canvas version
`1796742103-7070` (sha256).

- Found and fixed on the way: two broken color holes in HubRelease (repo and
  canvas), and two briefs whose quoted HTML tripped the link check.
- Task 4 split from the plan: the palette test checks the 38 boards that keep a
  palette object. The other hex values (81) are content, such as brand logos
  and image thumbnails, not UI.
- Left open: the light hover drift (`drift` in `tokens.json`), and toolchain
  ADR 0001. The board notes assume GPUI.
