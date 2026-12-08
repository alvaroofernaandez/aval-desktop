# Agent session UI · shared spec for the canvas boards

Goal: aval desktop's native, animated conversation with the agent (like gentle-shell-gpui's
session view), NOT a terminal. Real shells stay one click away. Copy in English.

## Where things go
- Canvas dir: design/canvas/ (write .dc.html here).
- Lint every file: `node scratch/tools/prep.mjs <file>` must exit 0.
- Format rules: artifact-type/reference/format.md (already read): holes are dotted lookups only,
  compute in renderVals(); `class` works; `<helmet><style>` may hold @keyframes and classes;
  attributes on dc-import arrive as STRINGS (coerce: `const on = v => v === true || v === 'true'`);
  no global keydown handlers; no innerHTML; real <button>/<a>; aria-label on icon-only buttons;
  icons inline stroke SVG; never emoji. Keep `<script src="./support.js"></script>` exactly.
- Copy the head, helmet font link and file skeleton from Workspace.dc.html.
- Icons: scratch/icons.json (Lucide inner markup, viewBox 0 0 24 24,
  fill none, stroke currentColor, stroke-width 2, round caps/joins). Sizes 14 (rows) or 16 (buttons).
  Missing icons may be drawn by hand in the same style (e.g. arrow-up = `<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>`,
  paperclip, globe, loader).
- Logo dots: scratch/logo/out/dots.json
  (`glyph`: {c:10.7, d: path of `M x y h0` dots, 543 dots, viewBox 0 0 512 512 — check the bounds},
  `icon_pix.art`: 16x16 ascii art, 24 lit cells: the a✓_ mark).

## Tokens (same as TitleBar.dc.html; light hover is #e6e6e6)
dark:  win #000000 panel #0b0b0b raised #141414 hover #1c1c1c sel #262626 border #2e2e2e strong #808080
       fg #ffffff muted #a3a3a3 ok #98bb6c warn #e6c384 fail #e46876
light: win #f0f0f0 panel #ffffff raised #ffffff hover #e6e6e6 sel #e6e6e6 border #d4d4d4 strong #6b6b6b
       fg #000000 muted #525252 ok #5a7339 warn #77713f fail #c34043
ANSI (code and terminal text) = Workspace.dc.html `A` table, dark and light.
Tints: okBg/failBg/warnBg = the state colour at 12% alpha (dark) / 10% (light), as rgba strings from renderVals.
Type: Inter (UI), JetBrains Mono (paths, commands, numbers, code). Sizes: 14/22 body, 13/20 steps,
12/16 meta, 11 kbd. Weights 400/500/600. No uppercase labels.

## The idea
The logo's lit dots are the agent's face. A small LED made from `icon_pix.art` (crop rows 4–12,
cols 2–12: 11x9 cells, 24 lit) shows what the agent is doing. Nothing else in the window moves
when the agent is idle except the cursor dots. While it works, a faint dot field in the pane's
side gutters lights in a slow upward sweep (never behind text).

## Motion (shared CSS; paste into every file that animates, inside <helmet><style>)
```
@keyframes av-wave{0%,100%{opacity:.25}35%{opacity:1}}
@keyframes av-blink{0%,49%{opacity:1}50%,100%{opacity:0}}
@keyframes av-pulse{0%,100%{opacity:1}50%{opacity:.35}}
@keyframes av-fill{0%,8%{opacity:.18}20%,80%{opacity:1}92%,100%{opacity:.18}}
@keyframes av-shimmer{0%{background-position:130% 0}100%{background-position:-30% 0}}
@keyframes av-appear{from{opacity:0;transform:translateY(6px)}to{opacity:1;transform:none}}
@keyframes av-pop{0%{opacity:0;transform:translateY(12px)}70%{opacity:1;transform:translateY(-.4px)}100%{opacity:1;transform:none}}
@keyframes av-spin{to{transform:rotate(360deg)}}
@keyframes av-orbit{to{transform:rotate(360deg)}}
@keyframes av-sweep{0%{background-position:0 120%}100%{background-position:0 -120%}}
@keyframes av-attn{0%{box-shadow:0 0 0 0 rgba(230,195,132,.40)}100%{box-shadow:0 0 0 10px rgba(230,195,132,0)}}
.av-appear{animation:av-appear 220ms cubic-bezier(.22,1,.36,1) both}
.av-pop{animation:av-pop 340ms cubic-bezier(.34,1.3,.64,1) both}
.av-spin{animation:av-spin 800ms linear infinite;transform-origin:50% 50%}
.av-blink{animation:av-blink 1s steps(1,end) infinite}
@media (prefers-reduced-motion:reduce){.av-m,.av-appear,.av-pop,.av-spin,.av-blink{animation:none!important}}
```
Every looping element also carries class `av-m`. Durations follow gentle-shell-gpui
(appear 220 ms ease_out_quint rise 6 px; pop_in 340 ms spring 12 px ~3% overshoot; spinner 0.8 s;
shimmer 2.0 s; pulse 0.35–1.0 over 1.4 s; send orbit 2.4 s; answer line fade 500 ms).
GPUI mapping (verified in gentle-shell-gpui crates/app/src/shared/ui.rs):
`.with_animation(id, Animation::new(Duration::from_millis(220)).with_easing(ease_out_quint()), |el, t| ...)`,
loops with `.repeat()`, breathing with `gpui_kit::pulsating_between(0.35, 1.0)`; live indicators paint on
an overlay off one shared clock (~33 ms frame) so the transcript is not rebuilt.

LED states (prop `state`): idle = mark lit in fg, the 3 cursor cells blink (av-blink 1 s);
thinking = every lit cell runs av-wave 1.2 s with delay (col+row)*70 ms (a diagonal wave);
tool = av-fill 1.6 s, delay = reading-order index*55 ms (cells light in sequence);
waiting = all cells warn colour, av-pulse 1.4 s; done = all cells ok colour, static;
error = all cells fail colour, static; off cells (unlit) drawn at 10% fg so the grid reads as a panel.

Shimmer text ("Thinking", "Working"): inline style
`background:linear-gradient(90deg, M 0%, M 40%, F 50%, M 60%, M 100%);background-size:200% 100%;
-webkit-background-clip:text;background-clip:text;color:transparent;animation:av-shimmer 2s linear infinite`
with M = muted, F = fg (string computed in renderVals, bound as one hole).

## Data model behind it (for notes and copy)
aval desktop talks to agents through `aval acp` (aval ADR 0017: hand-rolled ACP proxy, marked unverified).
- `session/update` → `user_message_chunk`, `agent_thought_chunk` (Thought), `agent_message_chunk`
  (answer, streamed), `tool_call` / `tool_call_update` (kind: read, edit, delete, move, search, execute,
  think, fetch, other; status: pending, in_progress, completed, failed), `plan` (entries with
  priority high|medium|low and status pending|in_progress|completed), `available_commands_update`
  (slash menu), `current_mode_update` (mode chip).
- `session/request_permission` with options allow_once, allow_always, reject_once, reject_always;
  outcome selected | cancelled.
- `terminal/create|output|wait_for_exit|kill|release`: the AGENT asks the CLIENT to run commands, so
  every command runs in a real PTY owned by aval desktop (alacritty_terminal). An execute card embeds
  that terminal live; "Open in pane" moves it into a full terminal pane where you can type.
- `session/cancel` = Stop (Esc twice: "Press Esc again to stop").

## Window and session pane (1280x820, matches Workspace)
Root bg t.win. TitleBar 36 px (`<dc-import name="TitleBar" theme tab="0" bell="3" core="ok" bell-open="false" right-open="false" hint-size="1280px,36px">`).
Body: padding 6, gap 6. Sidebar 260x772 (`<dc-import name="Sidebar" theme active="main" hint-size="260px,772px">`).
Session pane 1002x772: bg t.panel, 1px t.border, radius 12, overflow hidden, position relative.
- Header 44 px, bottom border t.border, padding 0 12: left = LED (md) + title 14/600 "Add backoff to the
  core link reconnect" + chip mono 12 muted "claude · acp" ; right = plan pill (see Plan island),
  button "Changes" with file-diff icon and mono "+82 −4" (ok/fail colours), button "Shell" with
  square-terminal icon and kbd "⌃`", icon button ellipsis "More".
- Transcript: centered column 680 wide (gentle uses ≤760; 680 fits the 1002 pane with gutters for the
  dot field). Items stack with 16 px gaps. The transcript box is anchored to the BOTTOM
  (flex column, justify-content:flex-end, overflow hidden) with a 48 px top fade (gradient from panel
  to transparent) so long content reads as scrolled, never clipped mid-composer.
- Rail: on the pane's right edge, 18 px gutter: one 2x10 px mark per user message, current one fg,
  others t.border.
- Dock (bottom, 680 wide, centered, 16 px bottom margin): activity line 24 px, then Composer 680x112.
  Activity line while running: mono clock "1:12" muted, 1 px divider, LED sm (tool), shimmer
  "Working", muted current tool truncated "cargo test -p protocol", right side kbd "esc" + "to stop"
  muted. While waiting on permission: shield icon warn + "Waiting for your answer". Idle: empty.

## Transcript items (pixel spec; Session and the Transcript kit must match)
1. User message: right-aligned, max 560, bg t.raised, 1px t.border, radius 16 16 6 16, padding 10 14,
   14/22 fg. Attachment chips under text: height 24, radius 6, bg t.sel, mono 12 ("@ crates/protocol").
2. Thought: row 28: sparkle icon 14 muted + italic 13 muted "Thought" + mono 12 muted "6 s" + chevron.
   Live: "Thinking" in shimmer + LED sm thinking, open, its text streams 13/20 muted italic with
   a 1 px t.border left rule, padding-left 12. Done: folded.
3. Tool step line (collapsed, no card): height 28, gap 8: status (completed = nothing extra, kind icon in
   muted; in_progress = 14 px spinner (loader arc, av-spin); failed = circle-x fail), kind icon 14
   (read=file-text, edit=file-diff, search=search, execute=square-terminal, fetch=globe, think=brain,
   delete=x, move=arrow-right, other=workflow), title 13 fg ("Read", "Edit", "Ran"), subject mono 12 muted
   (path or command, ellipsis), right: mono 12 meta ("212 lines", "+64" ok, "−4" fail, "0.41 s") + chevron 14.
   Rows that appear get class av-appear.
4. Grouped run (2+ finished quiet steps): one line 28 px: the kind icons (14, muted, overlapping by 4)
   + 13 muted "Read 2 files · Searched 1 time · Edited 2 files · Ran 1 command" + mono 12 "38 s" + chevron.
   Expanded: the summary stays on top and the step lines follow, indented 22 px.
5. Expanded edit card: radius 10, 1px t.border, header 32 (icon, path mono 12, +n −n, collapse chevron),
   code well mono 12/18: gutter line numbers muted 32 px; added lines bg okBg with "+" ok; removed lines
   bg failBg with "−" fail; max 12 lines then a fade and "N more lines" muted 12.
6. Execute card (the escape hatch): radius 10, 1px t.border, header 32: square-terminal icon, command mono
   12 fg "cargo test -p protocol", muted "~/code/aval"; right: button "Open in pane" (external-link 14
   + 12 text, ghost, 28 high). Body: the embedded live terminal, bg panel-dark (#0b0b0b in dark; light
   uses #ffffff with t.border), mono 12/18 ANSI, last 8 lines, cursor cell blinking while running.
   Footer 28: running = spinner + "Running" + mono "3.1 s"; done = check ok + "Done" + "exit 0 · 0.41 s";
   failed = circle-x fail + "Failed" + "exit 101 · 2.3 s".
7. Plan island (ACP `plan`): pill 36 px docked top-right of the pane, 12 px below the header
   (pane ≥ 800 px), radius 18, bg t.raised, 1px t.border: LED-like equalizer of 3 bars (one per entry:
   done ok, in progress fg with av-pulse, pending t.border) + "Plan" 12/600 + mono 12 muted "2 / 3".
   Open: card 320 wide, rows 26: status glyph (check ok / spinner / hollow circle muted) + 13 text
   (completed muted, in progress fg 500, pending muted) + mono 11 muted "high" for high priority.
   Opens with av-pop.
8. Assistant answer: no bubble, 14/22 fg, paragraphs gap 10, inline code mono 13 bg t.sel radius 4
   padding 0 4. Code block: radius 10, 1px t.border, header 32 (pill "Rust" 12 bg t.sel radius 999 +
   path mono 12 muted + copy icon button), body bg t.raised mono 13/20 ANSI colours.
   STREAMING (aval streams `agent_message_chunk`, unlike gentle-shell which shows the answer whole at
   the end): finished paragraphs render as markdown; the current paragraph is plain text ending in a
   caret 2x16 fg with av-blink; a 2 px "answer line" in the left margin (x = −14 px) grows with the
   text, colour t.strong, and fades over 500 ms when the message ends.
   Done: hover action row "Copy", "Fork from here" (12 muted, icon buttons with labels).
9. Permission request (ACP request_permission): docks ABOVE the composer in the composer column (as
   gentle-shell docks dialogs over the composer), class av-pop + av-attn 1.2 s twice. Card radius 14,
   1px warn, bg warnBg, padding 14: shield icon warn + 14/600 "Run cargo test -p protocol?" + 12 muted
   "claude wants to run a command in ~/code/aval". Command well mono 13. Buttons row: "Allow once"
   (primary: bg fg, colour win) kbd 1, "Always for this session" (1px t.strong) kbd 2, "Deny" (ghost)
   kbd 3, right-aligned muted 12 "Esc cancels". Composer below goes to state `permission`.
10. Turn footer (done): row 28 under the answer: file-diff icon + 12 "Changed 2 files" + mono "+82 −4"
   + link-button "Review" (a href="Review.dc.html"); right: mono 12 muted "1m 48s · $0.42".
11. Notices: cancelled ("Stopped by you after 42 s", muted, circle-stop icon), failure card (circle-alert
   fail, border fail 35%, "claude exited with code 1", button "Open log"), rate limit (warn, "Rate limited,
   retrying in 30 s").

## Composer (Composer.dc.html, 680x112 root; popovers absolutely positioned above, bottom:100%+8)
Props: theme (dark|light), state (idle|typing|slash|mention|model|running|permission|offline).
Box: bg t.raised, radius 14, 1px t.border (t.strong when typing/slash/mention), padding 12 14 10.
Text area 14/22 (2 lines tall): placeholder muted "Ask the agent, @ adds context, / runs a command".
Bottom row 32 px: left = attach (paperclip, aria "Attach files"), model chip ("claude · Opus 5.5" with
a 6 px ok dot + chevron-down), effort chip (gauge icon + "high"), mode chip (shield icon + "Ask first");
right = context ring 16 px (svg circle, 38% arc in fg on t.border track) + mono 11 muted "38%",
mono 12 muted "$0.42", send button 32x32 radius 999 bg fg with arrow-up in win colour.
- typing: text "Also make the cap configurable from Settings" + caret av-blink; send enabled.
- slash: text "/re" + popover 680 wide max 256 high, section label 12 muted "Commands", rows 36:
  `/review` mono accent(fg 600) + "Review the changes in this session" muted, `/relay` "Hand the work to a
  fresh context", `/rename` "Rename this session", `/resume` "Open an earlier session"; first row bg t.sel;
  footer hint "↑↓ to move · ↵ to run" muted 11.
- mention: text "Check @link" + popover of files rows 32: file icon + mono 12 path, muted folder:
  crates/protocol/src/link.rs (selected), crates/app/src/core_link.rs, docs/adr/0008-process-boundary-core-memory-desktop.md.
- running: text "Also add jitter" + a warn chip above the text row "1 queued · sends when this turn ends"
  with an x; send button becomes Stop (bg fail, 10 px white square) with an orbit: a 36 px ring around
  it whose conic gradient streak (fg → transparent) rotates av-orbit 2.4 s linear; tooltip text not drawn.
- permission: whole composer at 55% opacity, placeholder "Answer the request above to continue",
  send disabled (bg t.sel, icon muted).
- offline: border fail, a strip on top "Core is reconnecting · your message waits" warn, send disabled.

## LED component (Led.dc.html)
Props: theme, state (idle|thinking|tool|waiting|done|error), size (sm|md|lg).
Grid 11x9 from icon_pix.art rows 4–12 cols 2–12. Cell pitch sm=2 (dot 1.5, box 22x18), md=3 (dot 2.2,
box 33x27), lg=8 (dot 6, box 88x72). Draw dots as an SVG with one <circle> per cell (99 cells; unlit at
10% fg). Root size = box size; importers use hint-size accordingly. aria-label "Agent: thinking" etc.

## Brand marks (the owner asked for the official logo of everything mentioned)
Component: project/Brand.dc.html (done; generated by agent-ui/gen-brand.mjs; metadata in agent-ui/brands.json).
Props: brand, size (height px), tone (brand|mono), theme (dark|light). Brand colour where it reaches 3:1
on the ground, ink otherwise; tone="mono" draws currentColor (use in muted or disabled contexts).
Slugs: anthropic claude openai gemini opencode acp mcp github git npm homebrew mermaid rust macos windows
linux zed jetbrains alacritty. All are square except acp (width = 2.623 x size) and macos (4.255 x size).
Insert pattern (the span sizes the box; dc-import attributes are strings):
`<span style="display:inline-flex;width:14px;height:14px;flex:none"><dc-import name="Brand" brand="claude" size="14" theme="{{th}}" hint-size="14px,14px"></dc-import></span>`
(`theme` = the board's own theme value; a literal "dark"/"light" where the board has no theme prop.)
Rules: marks go in chrome only (chips, rows, headers, legends, pickers, platform labels), never inside
terminal output, code or prose sentences; one mark per item, 12–16 px in rows, up to 32 px on sheets;
gap 6 px to its label. The Apple logo is NOT used (Apple's trademark rules bar third-party use);
macOS uses its wordmark. Kanagawa and Inter have no official mark: leave them as text.
Mapping: claude = Claude Code runtime and the Opus/Sonnet/Haiku models; anthropic = provider group
header; openai = Codex; gemini = Gemini CLI; opencode = OpenCode; acp = "via ACP" (session header,
Settings agents); mcp = MCP tool steps and MCP server rows; github = PRs, issues, remotes; git = branch
chips, Git panel, git checks; rust = "Rust" code pills, cargo task rows; npm = npm tasks; homebrew =
install via brew; mermaid = diagram headers; macos/windows/linux = platform labels; zed = GPUI / gpui-kit
mentions; jetbrains = JetBrains Mono credit; alacritty = terminal engine (alacritty_terminal).

## Composer additions
- Model chip: claude mark 12 + "Opus 5.5" + chevron-down (replaces the dot).
- New state `model`: popover "Agent and model", 380 wide, groups with a 12/600 header carrying the
  provider mark: Anthropic · Claude Code (rows with the claude mark: "Opus 5.5" checked, "Sonnet 5.5",
  "Haiku 5.5"); OpenAI · Codex ("Default model"); Google · Gemini CLI ("Default model"); OpenCode
  ("Default model"). Footer: acp mark 10 high + 12 muted "Every agent connects through ACP".
- Session header chip: claude mark 14 + "Claude Code" + 12 muted "via" + acp mark 10 high.
