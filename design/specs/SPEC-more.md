# More boards: what the canvas still lacks (2026-12-08)

The owner says: "the water reminder, how subagents look, and surely many more things" are missing.
The gaps were checked against the approved scope (scratch/issues.md, #27).
These are OUT, so do not draw them: the embedded browser, device simulators, agent HTML pages, the diagram canvas,
charts, YOLO modes, animated backgrounds, music, decorative animations (comets, typing effects, the welcome rose), and Gentle Tower.

Reference app: gentle-shell-gpui at scratch/g. Its docs/features.md is at
scratch/gsg-src/repo/docs/features.md. aval core is at the aval repo (docs/cli.md, docs/guide.md).
Take behaviour from the reference, never its look: every board is in aval's look (Tokens, Components, Motion boards;
monochrome ink, ok #98bb6c/#5a7339, warn #e6c384/#77713f, fail #e46876/#c34043, Inter + JetBrains Mono, the dot-matrix LED).

## Shared rules (all boards)
- Files go in design/canvas/<Name>.dc.html. They are dc runtime boards, as the existing ones:
  - keep the `support.js` script tag in the head;
  - write `class Component extends DCLogic`; holes are `{{a.b}}` only;
  - constants go in a cached `k()`, never top-level code;
  - looping elements get class `av-m`, and `@media (prefers-reduced-motion:reduce)` stops them.
- Props: `theme` dark|light (default dark) where it makes sense, plus a `scene` enum for prototypes. Set `$preview` to the real size.
- Timers: the `clear()` and `later(ms, fn)` pattern from Onboarding.dc.html. The loop stops when the user takes over.
- Lint: `node scratch/agent-ui/lint-all.mjs <Name> [<Name>…]` must pass.
- A prototype with timers needs a node test under scratch/agent-ui/more/. Use a mock DCLogic and a fake clock, as in welcome/test-welcome.mjs. Check that every scene renders and every hole resolves.
- Copy is English, short and concrete; sentence case; no exclamation marks. Every destructive dialog focuses Cancel.
- Mark data that aval cannot give today as "(unverified)" or "(proposed)" in the board's footnote, never as fact.
- Do NOT touch canvas.json, do NOT publish. Report: each file, its size, scenes, lint and test result, and a note for the canvas (≤ 60 words, English) per board.

## 1. Water.dc.html: the water reminder, for real (1280×820, interactive)
Behaviour (reference hydration/drops.rs):
- One 6 s show. It never takes input: the overlay is pointer-events none.
- 28 drops fall over 42 % of the timeline. Each fall takes 13–20 % of it, with gravity (y ∝ age²).
- Each drop lands on its own floor, 24–114 px above the bottom, with a flat ripple (18 dots, radius 6→40, y squashed ×0.28) and 5 spray dots.
- The card rises in at 8–20 % with a spring and a 14 px rise. The glass fills by the share of drops that have landed. Everything fades at 86–98 %.
- Reduce motion: the card only, with the glass already full.
aval's take:
- The window shows the workspace dimmed under it. Use `dc-import Workspace` scaled 1:1 with pointer-events none.
- The faint 20 px LED grid shows over it while it rains.
- Drops are 3-dot LED streaks that fall down grid columns. A ripple lights grid dots in a ring that fades.
- The glass is a dot-matrix glass, 13×16 dots at 4 px.
- Water colour: dark #7fb4ca with glint #c8e3ee; light #4d699b with glint #9fb5d9.
- The card says "Time for some water" and "Every 45 min · counted from the last one".
- At 6 s the card does not vanish. It shrinks and flies into the bottom-right toast slot and becomes the existing water toast: "Time for some water", "45 min since the last one", Snooze 15 min, ×. So the Toasts board stays true.
- "Hold while an agent waits" (from Settings): if an agent waits for you, the show holds until you answer. Draw that as a scene with the queue chip "1 waiting" and a held state.
- Scenes: play (loops every ~9 s: rain, card, dock into the toast), rain (frozen at ~30 %), full (card, glass full), toast (after), held (an agent waits), still (reduce motion).
- A small chip, as in Onboarding, has "Show it now" (replay) and stops the loop.
Also edit Settings.dc.html, Water section only:
- add a "Show it now" button row;
- change the switch's sub-copy to "A shower of light over the window, then a toast. Never a system notification.";
- keep the interval and "Hold while an agent waits" rows.

## 2. Subagents: Subagents.dc.html (1280×820, interactive) + SubagentStates.dc.html (sheet)
What a subagent is in aval desktop:
- A helper an agent starts for a sub-task, for example Claude Code's Task tool with a subagent type from aval's catalog (Explore, review-risk, design-reviewer, a11y-auditor, general-purpose).
- It reaches the app through `aval acp` as a tool call with nested tool calls. Nesting by the parent tool call id is (unverified).
- Spend per helper shows only if the adapter reports it; otherwise show time and steps.
Surfaces (behaviour from the reference, features.md "Agents" and "Session chips"):
- Transcript: the helper run is one card.
  - It shows a mini LED (Led.dc.html sm, its state), the type badge, the task label, the live last step, time and tokens.
  - Clicking it opens that helper's activity in the side panel. When the helper finishes, its result shows as a Markdown card titled with the type and status.
- Over the composer: a "Helpers 2/3" chip. Its card lists each helper's status, task and last step, and takes ↑/↓ and Enter.
  - A "Jobs 1" chip follows when background jobs run.
- Right sidebar, Agents slot, drilled into the focused agent:
  - a header: "2 active · 1 done · 4 m 10 s";
  - one row per helper: LED, type and label, model · effort, tokens, time;
  - clicking a row shows the activity thread (prompt, steps, result) with a back arrow and Stop. Stop asks first and focuses Cancel.
- Motion, the original part:
  - When the agent starts a helper, one dot buds off the agent's LED in the transcript, travels to the Helpers chip and becomes that helper's LED there (fly cubic-bezier(.65,0,.35,1), 700 ms).
  - When a helper finishes, a dot travels back from the chip into the transcript, where the result card opens (pop spring cubic-bezier(.34,1.3,.64,1)).
  - Parallel helpers bud one after another, 140 ms apart.
- Prototype play:
  - the agent "builder" starts 3 helpers: Explore "Find every caller of core_link", review-risk "Check the socket auth", a11y-auditor "Audit composer focus";
  - they run in parallel; Explore finishes first, then review-risk with 2 findings;
  - a11y-auditor is stopped by the pointer, through the Stop confirm;
  - the loop takes ~22 s. Take over and Replay work as in Onboarding.
- Scenes: play, spawn, running, activity (panel on one helper), done, stop (confirm open).
- SubagentStates sheet:
  - a helper row in every state: queued, running, waiting on you (the parent asks for permission for it), done, failed, stopped;
  - the transcript run card in each state, and the Helpers card and Jobs card;
  - the activity thread; the Stop confirm;
  - the "Background helpers" setting (Off/On), with the source that decides;
  - the quit warning line that counts helpers.

## 3. SessionChips.dc.html (sheet): what a session tracks, over the composer
- The chip row over the composer: Helpers, Jobs, "Changed 4" (files changed in this session), and the composer's context ring.
- The context ring card:
  - used and free tokens, as a bar by kind (system, tools, files, messages);
  - "Compact now";
  - the auto-compact switch;
  - aval relay: the threshold, and "Relay to a fresh context" (HubRelay has the full relay page).
- The Changed card: files with +/−, refreshed at each turn end; a click opens the diff (Review board).
- The Jobs card: newest first; running, done, or failed with its exit code; duration; a click opens the output.
- A Todos placement: the Plan board is the checklist, so only the compact "Tasks 2/7" chip that opens it.

## 4. Attachments.dc.html (sheet)
- The drop veil over the session: "Drop files here".
- Tiles of the same size: images numbered #1, #2; files with a glyph, extension caps and a name truncated in the middle.
- Paste an image. Refused: a folder, an image over 20 MB. A file deleted before sending shows a warning.
- How an attachment shows in the sent user message.

## 5. History.dc.html (sessions, ⌘⇧O)
- A picker over the workspace:
  - past conversations of this workspace first, then other projects (they open in a new tab);
  - fuzzy search (as `aval history <query>`);
  - each row: agent mark, title, last message, when, turns.
- Hover actions: ✎ rename in place (Enter saves, Esc cancels), and Trash with a confirm that names the session.
- "Load older sessions" loads 50 at a time. Enter resumes the session.
- Also the empty state and the "agent can't resume this one" state.

## 6. AppLife.dc.html (sheet): the app's own lifecycle
- The update pill in the title bar: Update → Updating (progress) → Restart. The failure copy: rate limited, app is translocated (macOS), not writable, verification failed (SHA256SUMS).
- Quit (⌘Q) with things running: a modal that names what stops (agents at work or waiting, helpers and background jobs, commands in terminals, unsaved files), with Cancel focused and "Quit anyway". With nothing running it quits at once.
- Closing an agent pane that is working asks first.
- After any close, a notice "Closed builder · Reopen ⌥⌘T".
- A tab whose folder is gone: "Folder not found" with the path, Try again, "New conversation in workspace", Close tab.

## 7. HubSkills.dc.html: aval hub › Skills and MCP
- Read aval docs/cli.md for `aval skills` and `aval mcp`: scope, token cost, calls over 30 days, on/off, --probe, --recommend. Use the real column names and flags.
- Same frame as HubOverview: a sheet over the workspace, with the nav grouped Health, Safety, Context, Ship. Add "Skills and MCP" under Context.
- Turning one off is a decision: preview what changes, then confirm.
