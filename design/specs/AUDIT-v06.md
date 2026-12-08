# Audit: the canvas against aval v0.5.0..HEAD (2026-12-08)

The aval peer session asked whether the canvas reflects what aval shipped since v0.5.0. This audit is read-only: no board, generator or canvas.json changed.

**Source.** I verified everything below in the aval repo at HEAD a00eea46.
- `git log v0.5.0..HEAD`: 182 commits and 56 merged PRs (#349–#407). The v0.5.0 tag is dated 2026-12-07, and every commit after it is from 2026-12-08.

**Size key:**
- **S** is copy or one row;
- **M** is a new state or card, or a board that may grow taller;
- **L** is a new board.

UI copy follows PLAIN.md: Spanish with "tú", no jargon, and technical anchors only on "Para el desarrollo:" lines.

---

## 1. Usage (2.7 Uso) — M
**Shows now.** Usage.dc.html is hand-written, with no generator.
- "Límites semanales":
  - claude "62 %", "Se reinicia en 2 d 6 h";
  - codex "18 %", "Se reinicia en 5 d 1 h";
  - gemini "! 84 %", aria "Límite semanal de gemini, cerca del tope", "Se reinicia en 9 h".
- A "7 días · 14 días" toggle.
- "Gastado en 7 días 22,10 $", "Gasto por día" bars in $, and "Por agente" in $.
- Canvas note (k2-notes-es.json "Usage"): "…el límite semanal de cada proveedor con el tiempo que falta para que se reinicie."

**Verified aval facts.**
- docs/core-protocol.md:58: `usage` (no params) returns `[{"provider","spend_usd","tokens","window":"7d","share_percent","limit_source"}]`. It has **no reset time** and **only the 7d window**.
- docs/usage-limits.md:3-9: a limit is never estimated. With no source, `share_percent` is null and `limit_source` is `none`. `spend_usd` appears **only under `usage.billing = api`** and only when something in the window is priced; otherwise it is null. The default billing is `subscription` (guide.md:776, 873).
- docs/usage-limits.md:13-25, limit sources:
  - claude: `status_line`;
  - codex: `session_file` (#397). Its row has 0 tokens and its spend is not read;
  - pi: `none`;
  - gemini: documented as `none` and **not returned** by `usage`.
- cli.md:111: `aval usage --window 5h|7d`, so there is no 14-day window.

**Gaps.**
- Gemini at 84 % is a number aval never produces.
- "Se reinicia en…" has no field.
- "14 días" has no source.
- Dollars are always shown, though they are null under the default billing.

**Minimal change:**
1. **Gemini row.** Remove the bar. Show "No disponible" muted, with the sub-line "Gemini CLI no publica su límite." Change the aria to "Límite semanal de gemini: no disponible".
2. **Replace "Se reinicia en …" with where the number comes from.** claude: "Según Claude Code". codex: "Según los archivos de Codex".
3. **Replace "14 días" with the billing mode,** because it is the only other state aval can produce.
   - The toggle becomes "Suscripción · Pago por uso". The title keeps "Últimos 7 días" as static text.
   - **Suscripción** (the default):
     - the KPI "Gastado" shows "No disponible", with the sub-line "Con suscripción no hay importe. Ves el texto procesado y el límite.";
     - the per-day and per-agent bars show "M tokens" instead of $.
   - **Pago por uso:** today's $ view.
   - Hint under the toggle: "Cambia cómo calcula aval el gasto."
4. **Footnote**, in the note text:

   > Para el desarrollo: método usage (solo 7 días; spend_usd y share_percent pueden ser null) · por día: aval usage --by day --json (CLI) · por agente: método agents · usage.billing = api|subscription.

5. **Canvas note:** drop "con el tiempo que falta para que se reinicie" and say "y de dónde sale; «no disponible» cuando el proveedor no lo publica".

**Files.**
- design/canvas/Usage.dc.html, edited by hand. The logic is at lines 120-150; `tot`, `rows` and `rg`.
- Note: agent-ui/k2-notes-es.json "Usage".
- Checks: lint-all.mjs and jargon.mjs. There is no test.
- Optional: pi is in the `usage` result too, but the canvas has no Pi agent or brand, so leave it out.

## 2. ModalsMaintenance (8.3 Decisiones · mantenimiento) — M
**Shows now** (gen-maintenance.mjs):
- **Insights dialog,** "¿Aplicar 2 lecciones?":
  - a row "Nueva … prefer-ctl-over-screen-scraping.md";
  - a row **"Cambia** Cada copia de una tarea usa su propio puerto… ~/.claude/lessons/worktree-ports.md" (line 146);
  - the footnote "Descartar guarda el parche como .rejected" (line 166).
- **Update:**
  - "¿Actualizar aval a 0.4.3?" with Canal "estable" and "Instala la versión nueva y vuelve a enlazar tus skills.";
  - "La actualización no terminó", which is the doctor-failed restore;
  - the dirty-repo variant.
  - There is no check-failed state and no undo after success.
- There is no `aval init`.

**Verified aval facts.**
- **insights --apply never replaces a lesson.** Answering `n` writes the findings to `suppressed.txt`, so they are not proposed again. Drafts come only from a failed command or edit that repeats at least 3 times in at least 3 sessions. The patch creates files under `config/claude/lessons/` in the aval repo. Source: guide.md:806-817 (#360, #361).
- **update:**
  - verifies SHA256SUMS and the attestation before replacing the binary. On a mismatch it says "la descarga no coincide con SHA256SUMS; no se cambió nada";
  - backs up first, and restores when doctor fails;
  - after success it says "Deshaz con: aval update --rollback";
  - `--check` has no side effects;
  - `main` has no binary: "actualiza un checkout con: aval update".
  - Source: internal/i18n/catalog_cli_es.go:310-332 and internal/core/update/rollback.go (#369-#373).
- **init:**
  - detects Node, Go or Python;
  - proposes CLAUDE.md, AGENTS.md, .worktreeinclude and odd/tasks/template.md.tmpl as diffs, with the real test, lint and typecheck commands;
  - writes **new files only, after `y`**. An existing file is never changed; its patch is shown;
  - warns when .gitignore does not cover a .worktreeinclude path;
  - a second run finds nothing to change.
  - Source: guide.md:331 and catalog_cli_es.go:62-70 (#396, #399, #405).

**Minimal change:**
1. **Insights.**
   - The second lesson becomes "Nueva", with no "Cambia" row.
   - Under each lesson add one muted line, "Por qué: `cargo test` falló 6 veces en 4 conversaciones." (the second: "…`PORT=3000` falló 3 veces en 3 conversaciones").
   - The footer becomes "Aplicar crea las 2 lecciones; nunca cambia una que ya tengas. Descartar hace que no se vuelvan a proponer."
   - Footnote: "Para el desarrollo: aval insights --propose y luego --apply [y/N]; n → suppressed.txt; los archivos van a config/claude/lessons/ del repo de aval."
2. **Update.**
   - In the confirm dialog, the safety line becomes: "Antes comprueba que la descarga es la que publicamos y guarda una copia. Si Salud falla, vuelve a la anterior."
   - Add one cell, "Actualizar: la descarga no coincide": "La descarga no coincide con lo que publicamos, así que no se ha instalado nada." Details: "SHA256SUMS no coincide". Buttons: Cerrar.
   - Add one cell, "Actualizar: terminado": "aval 0.4.3 instalada. Salud: todo bien." Buttons: "Volver a 0.4.2" and Cerrar (focused).
   - Footnote: "aval update --channel stable · --check sin cambios · --rollback; main solo desde una copia del repo."
3. **Init.** Add a new cell, "Preparar el proyecto (aval init)":
   - title "¿Preparar aval-desktop para los agentes?";
   - sub-line "Detectado: Rust y Node. Los agentes sabrán cómo probar y revisar este proyecto.";
   - rows:
     - Nuevo `CLAUDE.md`;
     - Nuevo `.worktreeinclude`;
     - Nuevo `odd/tasks/template.md.tmpl`;
     - Ya existe `AGENTS.md`, with the muted note "no se toca · ver el cambio propuesto";
   - warning "`.env` va en .worktreeinclude, pero .gitignore no lo cubre.";
   - safety line "Solo crea archivos nuevos; nunca cambia los que ya tienes.";
   - buttons Cancelar · Ver cambios · Crear 3 archivos;
   - footnote "Para el desarrollo: aval init --dry-run para la vista previa, aval init [y/N] para escribir; al abrir un espacio sin CLAUDE.md ni AGENTS.md, un aviso ofrece «Preparar»."

   Use the same language as the code the board shows: the canvas mock repo is aval-desktop (Rust).
4. **Canvas note:** add "comprobar la descarga y volver atrás tras actualizar, y preparar un proyecto".

**Files.**
- agent-ui/gen-maintenance.mjs. PREVIEW_H 2586 will grow with 3 cells; reflow handles it.
- Check: agent-ui/check-holes.mjs, lint-all.mjs.
- Note: agent-ui/es/K3.json "ModalsMaintenance".

## 3. CoreMap (8.1 aval core · qué cubre la app) — M
**Shows now** (gen-dq/coremap.mjs). There are 25 rows ("25 áreas"); the canvas note says "(25 filas)".
- **Actualizar** (line 31): "Canal estable o main; ahora 0.4.2 y hay 0.4.3. Actualiza y vuelve a enlazar." · "aval update (pregunta en la CLI)".
- **Aplicar lecciones** (line 35): "aval insights (pregunta [y/N])".
- **Lecciones** (line 28): "archivos en disco; sin método".
- **Uso** (line 38): "Cuánto gasta cada agente y cada modelo." · "usage · evento model.changed".
- **Relay** (line 26).
- There is no row for history or init, nor for the commands that only run in the terminal.

**Verified aval facts:** the same as sections 1 and 2, plus the following.
- cli.md entries:
  - history:122;
  - init:56;
  - standup:294;
  - bugreport:138;
  - eval:154;
  - bench:98;
  - profiles:32, plus `install --profile`.
- `aval relay simulate` (#381-#386), and relay.note (guide.md:1377).

**Minimal change:**
- **Actualizar:** "Canal estable o main. Comprueba la descarga, guarda copia y, si Salud falla, vuelve a la anterior." Dev: "aval update --check (sin cambios) · --rollback".
- **Aplicar lecciones:** dev "aval insights --propose, luego --apply [y/N]".
- **Lecciones:** dev "archivos en disco; aval lesson list|test; sin método".
- **Uso:** "Gasto y límite semanal de cada proveedor; «no disponible» si no lo publica." Dev "usage (7 días; importe solo con pago por uso)".
- **Relay:** add "Nota de traspaso opcional." to the text, and dev "relay.note (desactivada por defecto)".
- **New rows:**
  - "Conversaciones anteriores" · "Busca en tus conversaciones de todos los proyectos, con erratas, y las reanuda." · History · solo CLI · "aval history --json (solo Claude Code)" · needs "history.search".
  - "Preparar un proyecto" · "Propone CLAUDE.md, AGENTS.md y más; solo crea archivos nuevos tras tu sí." · ModalsMaintenance · solo CLI · "aval init --dry-run; pregunta [y/N]" · "ejecutar en una terminal" (P3).
  - "Solo en la terminal" · "Resumen diario, informe de fallos, pruebas de reglas, medir tiempos, perfiles de instalación y simular relay. Sin pantalla en la app, a propósito." · "—" · dev "aval standup · bugreport · eval · bench · profiles · relay simulate".
- **Count:** "25 áreas" becomes "28 áreas". The canvas note "(25 filas)" becomes "(28 filas)".

**Files.**
- agent-ui/gen-dq/coremap.mjs. The board height is computed (`${total}`).
- Note: agent-ui/es/K3.json "CoreMap".
- Check: lint-all.mjs. There is no dedicated test; test-dq covers DecisionQueue only.

## 4. HubRelay (9.1 aval hub · relay) — M
**Shows now** (gen-hub-a-relay.mjs).
- Estado: "Activo", "Hoy 7 veces", "Fallos 0,8 %", "La última vez… Antes 91 % / Después 4,5 %".
- "Cuándo actúa" and "Si algo falla" (levels 0–4).
- Historial columns: "Hora · Motivo · Antes → después · Nivel", with the motives:
  - "Tras un commit";
  - "Tras un plan";
  - "Al hacer sitio automáticamente";
  - "Al vaciar a mano".

  The named triggers are **already there** and match boundary-commit, boundary-plan, auto-compact and manual-clear.
- There is no handoff note, no time or cost per relay, and no quality after a relay.

**Verified aval facts** (guide.md:1347-1390, #366, #367, #368, #374, #401, #404):
- each relay line carries `relay_ms`, `install_ms`, `tier`, `freed_pct`, `capsule_tokens` and `tail_tokens`. `aval relay log` shows them;
- post-relay quality is `calls`, `rereads` and `repeats` over the first 5 tool calls;
- `relay.note = on` is off by default, and needs `aval relay enable` again afterwards. It asks the model for a short handoff note before a boundary **clear** only, and not at 95 % or more of the rate limit. It is at most 300 words and goes into the next capsule. Each note leaves a `note` line: `state` ready|failed|skipped, `cost_usd` and `latency_ms`.

**Minimal change:**
1. **Estado card:** add a switch row, "Nota de traspaso", off. Sub-line: "Antes de vaciar la conversación, el agente deja una nota corta para la siguiente. Cuesta una llamada más."
2. **Historial:** add one column, "Tardó", with values like "0,8 s". Rows that had a note get a small "nota" chip. The latest row gets one muted line under it: "Después: releyó 1 archivo, no repitió comandos · nota lista, 0,02 $".
3. **Footnote:** "aval relay status|log --json · métricas: relay_ms, freed_pct, quality (calls, rereads, repeats) · relay.note (off) · simular políticas: aval relay simulate (solo CLI)".

The left column has fixed heights (224, 100 and 200 px), so the switch row needs about 28 px. Take it from the "Si algo falla" card, or let the Estado card grow.

**Files.**
- agent-ui/gen-hub-a-relay.mjs.
- Check: agent-ui/hub-a-check.mjs and k4-check.mjs HubRelay.
- Note: agent-ui/k4-canvas-es.json "n-HubRelay": add "y la nota de traspaso opcional".

## 5. HubNotes (9.2 aval hub · notes y lecciones) — S
**Shows now** (gen-core/notes.mjs). The Lecciones card:
- has "~/.claude/lessons", lesson rows, "Probar con un comando · aval lesson test", and a "Lección nueva · borrador" with "Demasiado larga: 1.342 de 1.200 caracteres" and "Se activaría con cualquier comando". These are **already correct** for `aval lesson`;
- has **no entry to Insights' proposals**, although ModalsMaintenance's footnote says it opens from "Notes y lecciones › «Revisar»".

**Verified aval fact:** `aval insights --propose` drafts lessons from repeated tool errors, and `--apply` asks before creating them (guide.md:806-817).

**Minimal change:**
- At the top of the Lecciones list, add one row: "2 lecciones propuestas", with a "Revisar" button that opens the ModalsMaintenance dialog.
- Sub-line: "Insights: busca errores que se repiten en tus conversaciones y propone una lección."
- Footnote: add "aval insights --propose|--apply".

**Files.**
- agent-ui/gen-core/notes.mjs.
- Check: k4-check.mjs HubNotes.
- Note: k4-canvas-es.json "n-HubNotes": add "y las lecciones que propone Insights".

---

## No change needed
- **History (2.2):**
  - it already searches with typos ("Cada palabra tiene que coincidir: entera, por el principio, dentro de otra o con una letra mal. Solo se buscan tus mensajes, no las respuestas.");
  - it shows "Otros proyectos · se abren en otra pestaña" and resumes;
  - the canvas note already cites `aval history`.

  Optional footnote nit: aval history indexes only Claude Code transcripts (guide.md:819-821), so the app needs its own index for Codex, Gemini and opencode.
- **AppLife (1.7):** it is the desktop app's own updater, not `aval update`. Its "La descarga no coincide…" copy already matches PLAIN.md.
- **HubOverview:** it already has Versión "estable", "Hay una versión nueva: Actualizar" and "Última comprobación", which are what `aval update --check` feeds.
- **HubBackups:** update backups use the same store. A row "Antes de actualizar aval" would be nice mock data, but the board is not wrong without it.
- **HubRelease and ReleaseFlow:** these are `aval release`, publishing your own versions, which is unrelated to the update channels.
- **Settings:** these are the desktop's own preferences. The aval config keys belong on the boards they affect:
  - usage.billing → Usage;
  - relay.note → HubRelay;
  - `usage.budget.headless.7d` caps headless consumers, which the app does not show.
- **Palette and Leader:** they list app actions, not core commands.
- **Onboarding, OnboardingStory and Workspace:** they have no bootstrap step. The init entry ("Preparar" on a space without CLAUDE.md or AGENTS.md) is described in the new ModalsMaintenance cell's footnote, which leaves the 25 s prototype alone.
- **CoreStates:** protocol v1 is unchanged and there are no breaking changes. CoreMap's "Tuberías de Windows: sin hacer" is still true (see below).
- **SessionChips:** the relay thresholds (50 % and 60 %) are unchanged.
- **HubSkills:** insights reports skills that were never used, but that is a CLI report; no board needs it.
- **Version strings** (0.4.2, 0.4.3, 0.12.0 and so on): these are sample data, not claims.

## Peer claims not verified, or wrong
1. **"55 PRs, #346-#407".** Git shows 56 merged PRs, #349–#407, after the v0.5.0 tag (2026-12-07). Minor.
2. **"spend_usd y share_percent vienen null cuando el proveedor no los expone".** This is true for `share_percent` only. `spend_usd` is null unless `usage.billing = api` and something is priced, whatever the provider (usage-limits.md:8-9). Gemini is not returned at all (usage-limits.md:22-25).
3. **"Contrato público… que desktop consume".** ADR 0018's contract covers config keys, CLI, hooks and generations. contract.md:142-143 lists **core-protocol.md as NOT part of it**: the protocol desktop speaks has its own version (1). `relay.note` is not among the guaranteed keys (contract.md:22-24).
4. **"Las terminales de core funcionan en Windows".** The Pty seam and ConPTY backend exist (internal/term/pty/pty_windows.go). But `aval ctl serve` is unix-only: cmd/aval/ctl_serve_other.go returns unsupported, and core-protocol.md:11 says "Windows named pipes are not built". So desktop cannot connect to core on Windows yet.
5. **The relay's "coste medido".** It is time, freed share and token counts (relay_ms, install_ms, freed_pct, capsule_tokens). Dollars exist only for the optional note (`cost_usd`).
6. **Verified as stated:**
   - Codex's weekly share from its session files (#397), though its row has 0 tokens and no spend, and the field is UNVERIFIED against a live account;
   - `aval update`: channels, check, rollback, checksum plus attestation, backup and restore on a failing doctor;
   - history, insights, lesson, init, standup, bugreport, eval, profiles and bench, as in cli.md;
   - appdirs keeps the XDG and APPDATA paths.
