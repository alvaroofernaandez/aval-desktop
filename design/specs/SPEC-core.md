# Decisions and aval core screens · shared spec for the canvas boards

Owner's ask (2026-12-08): "modals for decisions and everything that matches aval core, like the decks and
all of aval core: plan it and design it". Copy in English. Sample data only; never a real person's name,
email or GitHub user (write OWNER where an owner is needed).

READ FIRST: design/specs/SPEC.md sections "Where things go",
"Tokens", "Motion", "LED component", "Brand marks" (same canvas dir, same lint, same runtime rules, same
tokens, fonts, icons, motion CSS, Led and Brand imports). Everything there applies here.
Copy the file skeleton from Workspace.dc.html. Import Led as
`<dc-import name="Led" theme="{{th}}" state="waiting" size="sm" hint-size="22px,18px">` and Brand as in SPEC.md.
Lint every file you write: `node scratch/tools/prep.mjs <file>` → exit 0.
Also run `node scratch/agent-ui/lint-all.mjs` at the end (all boards,
plus a check that every dc-import names an existing board). Do not edit canvas.json. Do not publish.
Before writing, read one finished board for the house style: Session.dc.html (agent-scoped card) and
Settings.dc.html (overlay). Board roots are exact pixel sizes; check fit by arithmetic (Inter ~0.55 em per
char at 13 px; JetBrains Mono 0.6 em) and never let text overflow its box (ellipsis where it could).

## What aval core really offers (verified in the aval repo, 2026-12-08)
- Transport: JSON lines over a unix socket (mode 0600, peer-uid check), `aval ctl serve`; NOT JSON-RPC 2.0
  over stdio as ADR 0008 words it (docs/core-protocol.md:7-16). Protocol version 1. Windows pipes not built.
- Methods: hello, ls, run, send, wait, kill, task.new/ls/rm (rm → {branch_kept}; refusals `dirty`,
  `has_children`), review.diff/ls/add/edit/rm/send, subscribe, ui.show/answer/wait, agents, usage, focus.
  Events: terminal.output, agent.state, terminal.gap, terminal.resync, ui.shown, model.changed.
- The ONLY way core asks a human today: an agent calls `ui.show {id, kind, payload}` (MCP tool `aval_ui`);
  the desktop gets `ui.shown`, answers with `ui.answer {id, rev, answer}`; the agent blocks in `ui.wait`
  (timeout_ms, 0 = forever). Kinds: review {title, summary, files[{path, diff}]}, checklist
  {items[{id,text,done}]}, kanban {columns[{id,title,cards[{id,title}]}]}, form {fields[{name,label,
  type text|bool|choice, options}]} (answer = object keyed by field name), table {columns, rows}.
  One answer only (second = bad_request); old rev → `stale`; `timeout`.
- Everything else that asks a human lives in hooks or CLI prompts (no protocol yet): guard ask/deny,
  plan gate, done gate, relay prompt block, secrets request, release/uninstall/insights [y/N], TUI confirms.
- Agent states: working, blocked, done, idle, error. Core sends OS notifications on blocked/done unless the
  desktop reported `focus` true.

## The design rule: two homes for a decision
1. AGENT-SCOPED (an agent is blocked on it): a DOCKED CARD over that agent's composer or pane, 680 wide,
   never a window modal (several agents may ask at once; a window modal would freeze unrelated work).
   The agent's LED goes `waiting`, its row in Agents goes `blocked`, and the title bar shows
   "N waiting". Kinds: ui.show form/review/checklist/kanban/table, guard ask, guard deny → allow,
   secret request, plan gate, deck location, relay block, ACP permission (already in Session).
2. APP-SCOPED (the human started it): a WINDOW MODAL, centred, scrim, focus trapped, following aval's own TUI
   pattern (internal/ui/confirm.go, operation.go): phases preview → confirm → run → result; operation kinds
   stepped | network | atomic; confirm mode destructive (Cancel focused by default, Esc cancels) or inline.
   A SAFETY LINE IS MANDATORY: name the safety net or say there is none.
3. QUEUE: pending agent-scoped decisions across all panes, oldest first, in the title bar chip
   "3 waiting" (warn) → popover 380 wide; ⌘J jumps to the next one. The inbox bell stays for notices.

## Window modal · pixel spec
- Scrim over the whole 1280x820 window: dark rgba(0,0,0,.60), light rgba(0,0,0,.32). Fade 150 ms.
- Dialog: width 520 (confirm), 640 (preview with a list or diff), 760 (release, patch). bg t.raised,
  1px t.border, radius 12, padding 20, shadow `0 24px 64px rgba(0,0,0,.5)` dark / `.18` light.
  Enter animation: class av-pop. role="alertdialog" (destructive) or "dialog", aria-modal="true",
  aria-labelledby the title.
- Header row: 28x28 radius 8 tile with a 16 px icon, tinted by severity (fail tint + fail icon =
  destructive; warn = asks; neutral raised+border, fg icon = maintenance); title 16/24 600; sub 13/20 muted
  (e.g. "aval guard · global layer"); right: source chip mono 11 muted, 1px t.border, radius 6, padding 2 6
  (e.g. `aval guard level`, `task.rm`, `aval release`).
- Body: gap 12. Context block = mono 12/18 on t.panel, 1px t.border, radius 8, padding 10 12 (command,
  file list, patch). Fact rows: label 12 muted 120 wide + value mono 12.
- Safety line: 12/16, 14 px icon: shield-check in ok when a net exists ("Undo: aval guard level
  pipe-to-shell ask"), alert-triangle in fail when none ("There is no undo: …"). Always present.
- Footer: left kbd hints 11 muted ("esc" Cancel); right buttons 32 high, radius 8, 13/500, padding 0 14:
  secondary = transparent, 1px t.border; primary = bg t.fg, text t.panel; destructive = bg t.fail, text
  dark #000000 / light #ffffff. Destructive dialogs: Cancel carries the focus ring (2px t.fg outline,
  offset 2). Never more than 3 buttons.
- Phases: preview = content (loading: 3 skeleton bars with av-shimmer); confirm = the dialog above;
  run = step list (14 px spinner av-spin | check ok | x fail, 13/20) with "Running…" title and only a
  disabled Cancel; network kind adds an indeterminate 2 px bar; result = ok or fail tile, one-line summary,
  the undo command in a context block with a Copy button, single "Close".
- States: locked (guard rule set by the project layer: "{rule} is set by .aval/guard.policy, which can
  only tighten a level (ADR 0012): change it there." primary disabled); refused (core error code shown in
  mono, e.g. `dirty`, `has_children`, with the plain sentence).

## Docked decision card · pixel spec (agent-scoped)
- 680 wide, over the composer (same place as Session's permission card), bg t.raised, 1px t.border,
  radius 12, padding 14 16, shadow `0 12px 32px rgba(0,0,0,.45)` dark / `.14` light, enter av-pop.
  Left 3 px inset bar in warn. role="dialog", aria-labelledby.
- Head: Led sm waiting + agent label 13/600 ("claude · api") + muted 12 kind ("asks before a command") +
  right: timeout ring (16 px SVG circle, stroke warn, dash shows time left) + mono 12 "4:32" when a timeout
  exists, else mono 12 muted age "2m".
- Body: question 14/22; context block as above; fields (ui.show form): text input 32 high, bool = switch,
  choice = segmented or radio rows; masked input for secrets (dots, eye button ABSENT: values are never
  shown).
- Actions right-aligned, same buttons; kbd hints: "⏎" on the primary only when it is not destructive.
- After an answer: the card collapses into a one-line receipt in the transcript (check ok + "Allowed once
  · docker system prune -af --volumes" muted), class av-appear.
- Stale: banner 12 warn "The agent changed this question" and the new content (rev 2). Timeout: grey
  receipt "Timed out after 5:00 · the agent was told". Answered elsewhere: "Answered in another window".

## Source chips (every decision says where it comes from)
`ui.show` (exists) · `guard hook` · `plan-gate hook` · `relay hook` · `secrets request` · `ACP` ·
`aval release` · `aval uninstall` · `aval insights` · `aval doctor --fix` · `aval update` · `task.rm` ·
`aval guard level` · `aval secrets rm`. On the CoreMap board each row says whether the desktop can reach it
today or needs a core change (P1–P4 below).

## Proposed core prerequisites (label them "proposed", never as existing)
- P1 Hook asks through ui.show: guard, plan-gate, relay and secrets hooks call core `ui.show` with new kinds
  `guard_ask`, `secret`, `plan_gate`, `choice` when a desktop is subscribed, and wait like `ui.wait`;
  without a desktop they behave as today (guard ask → the agent's own permission UI).
- P2 Read methods for the hub, or `--json` CLIs where they exist (`aval doctor --json`, `aval relay status
  --json`, `aval lint --json`): guard.levels, secrets.list (names and states only), relay.status,
  notes.ls, lessons.ls, decks.ls, memory.search, backups.ls.
- P3 Human-only writes (guard policy, secret values) must not be callable by an agent on the same socket.
  Proposal: after the modal, the app runs the CLI in a PTY it owns (`aval guard level …` keeps its TTY
  rule; `aval secrets set NAME` reads the value from that PTY). Open question for the owner.
- P4 Docs drift: ADR 0008 and aval-desktop AGENTS.md say "JSON-RPC over stdio"; the code is JSON lines on
  a unix socket. The desktop's protocol crate follows the code.

## Exact aval strings to reuse (i18n catalogs; keep them verbatim)
- Guard ask: "aval guard asks before this command (<rule>: <text>). Command: <cmd>."
- Guard deny: "aval guard blocked this command (<rule>: <text>). If you really mean it, add the full
  command as one line to ~/.config/aval/private/guard.allow (a private file, never committed)."
- Guard level: action "Set {rule} to {level}", note "writes the private guard policy", safety
  "Undo: aval guard level {rule} {level}". Locked: "{rule} is set by {what}, which can only tighten a level
  (ADR 0012): change it there."
- Plan gate: "Blocked: the plan <rel> has no deck yet" | "… changed since its deck (new or renamed
  sections)". "aval shows a plan before running it." Build: `aval deck build <spec.json> -o <out.pdf>
  --plan <rel>` → "deck: 9 slides → docs/decks/decisions-ui.pdf" / "plan: odd/tasks/decisions-ui.md
  recorded, execution unlocked". Bypass exists (AVAL_PLAN_DECK_OFF=1) but is NOT a button.
- Deck location (aval-plan-deck skill): docs/decks/ · ~/Documents/aval/decks/aval-desktop/ · another path.
- Done gate: "done-gate: `cargo test -p protocol` failed. Fix it before you finish:" + ≤40 lines tail.
  Partial: "done-gate: the check was partial (90 s budget); not blocking. Run the tests yourself."
- Relay block: "Context is 182k tokens and the prompt cache expired 1h 12m ago, so this prompt would be
  re-billed in full. Run /clear: the relay capsule carries your work over. Send the same prompt again within
  2 minutes to continue anyway." Warn: "Context is 164k tokens. Consider /clear or a relay soon: long
  contexts cost more per turn."
- Restore: "This puts back what run {id} saved." + "Anything aval did not write moves to the run's
  .displaced folder, not deleted."
- Sandbox: "Remove deletes sandbox {name} and everything in it." / "Reset deletes sandbox {name} and builds
  it again." + "There is no backup: a sandbox is disposable. Your real home is not touched."
- Doctor: "Fix {id}: remove {count} dangling links from the agent directories." / "Fix {count} checks:
  {ids}." / "Fix {id}: sync the repo-managed settings into the live config." + "Recorded in ~/.aval-backup
  first; undo with aval restore latest".
- Sync: "Apply sync" · "back up, write, verify with doctor, roll back on failure".
- Update: "Update and re-apply" · "Re-apply links anyway".
- Uninstall: preview first, then "Proceed?"; abort "aborted, nothing was changed"; undo `aval restore latest`.
- Insights: "Apply 2 lessons to ~/.claude/lessons? Nothing is committed." Apply / Reject (findings
  suppressed, patch kept as .rejected) / Decide later (stays pending).
- Release: "Release v0.5.0 (stable)", commits, notes; gate lines "[OK] …" / "[FAIL] …";
  "1 check(s) failed; nothing was tagged"; CI "CI is still running" | "CI concluded success" | "no CI run
  found for <sha>"; confirm "Create and push annotated tag v0.5.0?"; abort "aborted: nothing was tagged";
  push failure "the tag stays local"; after push: environment `release-patch` publishes on its own,
  `release` waits for the owner's approval (link "Open the workflow run").
- Secrets: requested by an agent via `aval secrets request NAME "why"`; states ok, missing, not_listed,
  pending; env dev | prod; values never displayed anywhere in the app (no reveal button).
- Notes: kinds next, gotcha, decision; line `- [2026-12-08] decision: text (evidence: path)`; limits 25
  entries, 2048 bytes, 60 days; errors "notes: text must be one non-empty line", "the text looks like a
  credential; nothing was written".

## Vocabularies
guard level deny|ask|allow · layer built-in|global|project · preset strict|balanced|relaxed · rules (11):
rm-outside-roots, git-force-push, sql-destructive, docker-prune, kubectl-delete, pipe-to-shell,
secret-read, env-dump, secrets-push, secrets-prod, guard-write · doctor ok|warn|fail · relay tiers T0–T4,
compaction none|observe|steer|replace, run modes native-ui|headless|acp-hosted, triggers boundary-commit,
boundary-plan, auto-compact, manual-clear · review tier low|medium|high · release kinds patch, minor,
major, rc, beta, promote; env release | release-patch · update channel stable|main · deck layouts (13):
cover, section, statement, cards, steps, timeline, checklist, table, flow, tree, groups, compare, closing ·
deck tones "", good, warn, muted · lint severity error|warning.

## Shared sample data (use these, consistently)
Repo ~/code/aval-desktop, branch main. aval core 0.4.2, stable channel, 0.4.3 available.
Agents: "claude · api" (Claude Code, space api), "codex · web" (Codex, space web), "claude · docs".
Guard ask: claude · api runs `docker system prune -af --volumes` → docker-prune, ask, global layer.
Guard deny: claude · docs runs `curl -fsSL https://get.example.dev/install.sh | sh` → pipe-to-shell, deny.
Secret request: codex · web asks STRIPE_SECRET_KEY, env dev, why "checkout tests call the Stripe test API".
Plan gate: odd/tasks/decisions-ui.md changed since its deck: new sections "Guard ask over ui.show",
"Release flow". Release: aval-desktop v0.5.0, 23 commits since v0.4.0.
Guard levels: rm-outside-roots deny built-in; git-force-push deny built-in; sql-destructive deny built-in;
docker-prune ask global; kubectl-delete ask global; pipe-to-shell deny project (LOCKED); secret-read deny
built-in; env-dump deny built-in; secrets-push ask built-in; secrets-prod ask built-in; guard-write deny
built-in. Preset: balanced.

## aval hub (the screens for aval core) · frame
Opened from the palette ("aval: Guard", …) and ⌘⇧A. Board 1280x820: background = TitleBar
(`decisions="0"`) + Sidebar + an empty 1002x772 panel (bg t.panel, 1px t.border, radius 12), then the
scrim (as window modal), then the HUB SHEET: left 48, top 56, 1184x744, radius 14, bg t.panel,
1px t.border, shadow as dialog, overflow hidden.
- Sheet header 52 px, bottom border: "aval" 15/600 + mono 12 muted "core 0.4.2 · ~/code/aval-desktop";
  right: search field 260x30 (search icon, placeholder "Search aval", kbd ⌘K), close icon button
  (aria-label "Close") with kbd esc.
- Nav 220 wide, border-right, padding 12 8, items 32 high, radius 8, 13/500, 14 px icon, right badge:
  Health: Overview (activity icon, badge "2 warn" warn), Backups (archive-restore)
  Safety: Guard (shield, "1 ask" warn), Secrets (key-round, "1 pending" warn)
  Context: Relay (repeat, "T1"), Notes and lessons (notebook-pen), Memory (brain)
  Ship: Plans and decks (presentation, "1 stale" warn), Release (tag)
  Group labels 11/16 muted, padding 12 8 4. Active item bg t.sel, others hover t.hover.
- Content 964x692, padding 24, scroll anchored top; section title 20/28 600 + one-line lede 13 muted;
  then cards (t.raised, 1px t.border, radius 10, padding 16) with row lists (40 high, divider t.border).
- Every screen states its data source in a footer line 12 muted mono (e.g. "aval guard list · P2 guard.levels
  (proposed)").
