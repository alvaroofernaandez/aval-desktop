# Design

The design of aval desktop: 66 boards drawn at real size, the copy rules, the
tokens, and the tools that turn a board into a reference image. Code that builds
a screen copies its board. Where the app and the board differ, the app is wrong,
unless the board is: then fix the board first.

| Path | What it holds |
| --- | --- |
| [boards.md](boards.md) | The map: every board by flow and step, with its size, views and note. Start here. |
| [canvas/](canvas/) | The boards (`*.dc.html`) and `canvas.json`, the layout of the canvas. The source of truth. |
| [copy.md](copy.md) | How the app talks: plain Spanish, no jargon, the words to use and to avoid. |
| [tokens.json](tokens.json) | Colors, terminal palette, fonts, type, radii, sizes, spacing, motion and the LED. |
| [specs/](specs/README.md) | The briefs the boards were built from: intent, timers, pixel rules, which aval call feeds each screen. |
| [tools/](tools/) | The renderer, the screenshot tool, the board map generator and their tests. |
| `out/` | Reference images, made on demand and ignored by git. |

## Read a board

- A board is one HTML file. `<x-dc>` holds the template and `<helmet>` the fonts
  and CSS. The `<script type="text/x-dc">` holds `data-props` and a
  `Component` class.
  - `data-props` lists the views: `theme`, plus one enum such as `scene` or
    `state`. `$preview` gives the size.
  - `renderVals()` in the `Component` class returns every value the template
    reads.
- Template syntax:
  - `{{path}}` is a value.
  - `<sc-if value="{{p}}">` shows its content when `p` is true.
  - `<sc-for list="{{p}}" as="x">` repeats its content.
  - `<dc-import name="X" …>` places board `X` as a component, and its
    attributes are its props.
- Each board carries its palette as a `T` table (dark and light), and terminal
  text uses an `A` table. Both must match `tokens.json`.
- A scene's state is set in `componentDidMount`. Boards marked interactive in
  `boards.md` also play a tour on the canvas: their timers are in the logic, and
  the briefs in `specs/` describe them.

## Build a screen identically

1. Find the screen in [boards.md](boards.md). The note under it says what it is
   for and where its data comes from in aval.
2. Read the board for sizes, copy and states. Copy the text as it is: it already
   follows [copy.md](copy.md).
3. Take colors, type, radii, sizes and motion from [tokens.json](tokens.json),
   never as a typed value. Colors a board keeps for itself, such as brand
   logos, image thumbnails and the water reminder, come from that board.
4. Draw the reference with `node design/tools/shoot.mjs <Board>`. It writes one
   PNG per view to `design/out/<Board>/<theme>-<scene>.png`.
5. Screenshot the app at the same size, theme and scene, and compare it with
   the PNG in any image diff tool. A difference is a bug.

## Tools

| Command | Does |
| --- | --- |
| `node --test design/tools/` | Every board renders in every view; every board palette matches `tokens.json`; `boards.md` is up to date. |
| `node design/tools/render.mjs <Board> [prop=value …] > page.html` | One view as a static page. |
| `node design/tools/shoot.mjs [Board …]` | PNGs of every view, or only of the boards named. Needs Chrome, Brave or Chromium: set `CHROME` if it is not found. It also needs the network, for the fonts. |
| `node design/tools/boards.mjs` | Rewrites `boards.md` after `canvas.json` changes. |
| `node design/tools/jargon.mjs <Board> …` | Lists jargon in what a board draws, as an aid for the copy rules. |

## Limits of the reference images

- **Stills only.** Animation is frozen at rest. The motion lives in the Motion
  board, `tokens.json` and the Motion section of [SPEC.md](specs/SPEC.md).
- **No interaction.** A tour stays on its first frame. Hover and focus are drawn
  only where a scene draws them.
- **Our own renderer.** The canvas runtime belongs to another author and is not
  in this repo. `render.mjs` follows its rules for holes, conditions, loops and
  imports. It was checked by eye against the canvas on a few boards, not pixel by
  pixel on all of them.
- **Fonts.** The boards load Inter and JetBrains Mono from Google Fonts. The app
  must bundle both (SIL Open Font License).

## Open decisions

- **Toolchain, ADR 0001.** The board notes assume GPUI:
  - Components maps each piece to gpui-kit;
  - Motion gives the GPUI calls;
  - Workspace names the crates.

  It is not decided until the ADR records it. The boards are HTML and CSS, so a
  webview toolchain could reuse them almost as they are. A native one rebuilds
  them and checks the result against the PNGs.
- **Light hover.** `tokens.json` uses `#f2f2f2`, as the Tokens board does, but
  28 boards use `#e6e6e6`, the selected fill, as `specs/SPEC.md` asked. Both
  are listed under `drift` in `tokens.json`. Pick one, then align the boards.

## Keep the repo and the canvas in step

The boards are edited on the owner's design canvas, a claude.ai artifact. After
a change there:

1. Read every file of the live version into `design/canvas/`, replacing what is
   there.
2. Run `node design/tools/boards.mjs` and `node --test design/tools/`.
3. Commit with the artifact version id in the message.

A fix made here, such as a broken hole, goes to the canvas too, so the two never
drift.
