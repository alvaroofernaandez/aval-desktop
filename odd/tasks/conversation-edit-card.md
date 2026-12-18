# Edit card and markdown answers (#39)

Part of #39. Three chained PRs, each under ~400 changed lines.

## Goal

A file the agent edits shows as a card with its path, `+A −B` and the changed
lines, and the agent's answer reads as formatted text instead of raw markdown.

## Decisions

| We decided | Because | Instead of |
|---|---|---|
| The card is a pure model in `core/conversation/edit.rs`, fed by the `Diff` a step already carries | `wire.rs` already reads `diff` content; nothing new arrives | A new Item variant and a second copy of the diff |
| A step of kind edit with a diff is drawn as a card (`Line::Edit`) and leaves the folded group | The board draws the card in the stream; the footer still counts it | Folding it into "Editó 2 archivos" |
| Own line diff (prefix/suffix trim, LCS on the middle, capped) | `oldText`/`newText` are snippets; the crate has no diff dependency | Adding `similar` for ~40 lines |
| The footer counts come from the same diff | Card `+18 −4` and footer must agree; today the footer counts distinct lines | Two counters |
| Line numbers count from 1 inside the snippet; context is limited to 2 lines around a change | ACP gives no file offsets | Inventing offsets |
| Markdown parser is a pure function in core, hand-written, no dependency | No parser is installed; the subset (paragraphs, bold, inline code, fenced code, lists, links as text) is small | pulldown-cmark (new dependency for a subset) |
| An unterminated fence stays a code block | Answers stream | Waiting for the closing fence |
| No syntax highlighting, no caret blink/answer-line, no code-block copy actions in this slice | Separate pieces of #39; highlighting needs a grammar decision | Doing them here |

## Tasks (TDD, one commit each)

PR 1 (edit model)
1. Core: `edit::EditCard` (rows, counts, 12 visible, remainder) + `Line::Edit`; footer reuses the counts; i18n es/en "N líneas más".

PR 2 (markdown model)
2. Core: `markdown::parse` (blocks and spans) with tests for the subset, streaming fence and non-markdown text.

PR 3 (views)
3. App: `edit_card.rs` view wired in `transcript.rs`.
4. App: markdown answer view; the caret is not drawn yet.
5. Visual case for Transcript sections 5 and 7 if the harness can host them.

## Not done here

Syntax colours, copy/fork hover actions, caret and answer-line, folding the card ("Plegar"), "Revisar".
