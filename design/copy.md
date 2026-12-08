# Plain words: copy rules for every board (2026-12-08)

The owner says notices, permission asks, modals and everything else must read easily, with as little jargon and technical noise as possible, so the app is very intuitive.

What these rules cover:
- **Every string drawn inside the app window** (titles, body, buttons, chips, toasts, tooltips, empty states, errors) is UI copy, and these rules apply to it.
- **The board's own header and footnote** are for the team and are not UI copy. They may keep technical anchors (protocol names, file names, flags), but put those on a line that starts with "For the build:", not in the UI.

## Rules
1. **Lead with what happens and what it means for you,** in everyday words.
   - Write "builder wants to delete 3 files", not "tool call: rm -rf …".
   - Write "Couldn't reach aval", not "socket ECONNREFUSED".
2. **Keep it short.** Use one idea per line. A title is at most 6 words. A body is at most 2 short sentences.
3. **Buttons say what they do.**
   - Use "Allow", "Don't allow", "Delete 3 files", "Keep working", "Quit anyway".
   - Never use "OK", "Confirm", "Submit", "Proceed" or "Yes/No".
4. **Technical detail comes second.** This means the exact command, path, error or numbers. Show it smaller and muted (mono for commands and paths), or behind "Show details", folded by default. It is never the first thing you read.
5. **These never appear in UI copy:**
   - protocol and plumbing names: ACP, JSON, RPC, stdio, socket, PID, schema, payload, nonce, UUID or any id, hash or SHA;
   - exit codes as the message: say "Failed", and put "exit 1" in the details;
   - command-line flags (`--probe`), environment variables, snake_case names (`cancel_subagent`, `ui.show`);
   - stack traces, stdout/stderr (say "Output"), PTY (say "Terminal").
6. **Errors say what went wrong and what to do next,** with no blame and no code in the headline.
   - Write "Couldn't download the update. Try again in a few minutes."
   - The details line can say "GitHub limit reached (403)".
7. **Numbers people use.**
   - Use "2 min ago", "3 files", "about 1 min", "12 MB".
   - Never milliseconds, raw bytes, ISO dates or long decimals.
   - Put tokens in the details, or on the Usage board. Elsewhere, prefer "$0.42" or nothing.
8. **One set of status words everywhere:** Waiting to start · Working · Waiting for you · Done · Failed · Stopped.
9. **aval names keep their name.** These are aval, skills, guard, notes, relay, decks and so on. Each gets a plain sub-line the first time it appears on a screen. Examples:
   - "Guard: checks risky commands before they run."
   - "Skills: instructions the agent can load when it needs them."
10. **Show one keyboard hint per surface,** short ("Esc to close").
11. **Keep the existing tone:** sentence case, no exclamation marks, no "please" padding, no "Oops".
12. **Every destructive dialog still focuses the safe button.** Use "Cancel" or "Keep …".

## Permission ask: the one template
- **Title:** "<agent> wants to <plain verb phrase>". Examples: "builder wants to run the tests", "builder wants to edit 2 files", "builder wants to use the internet".
- **Why:** one line, only if the agent gave a reason. Example: "To check the fix works."
- **Exactly what:** the command or paths in a small mono box, folded after 3 lines.
- **Risk:** one plain line, only when it matters. Examples: "This deletes files. They go to the Trash." / "This can't be undone." / "This sends data outside your computer."
- **Buttons:** **Allow** (primary), **Always allow in this folder**, **Don't allow**. When the action is destructive, focus starts on Don't allow.

## Glossary: say this, not that (UI copy)
| Not this | This |
|---|---|
| subagent | helper |
| tool call, tool use | step |
| session (in UI) | conversation |
| context window, context 82% | "This conversation is 82% full" (ring tooltip "82% full") |
| compact, compaction | Make room, with the sub-line "Summarizes older messages so the agent can keep going." |
| auto-compact | Make room automatically |
| relay to a fresh context | Continue in a fresh conversation, with the sub-line "Carries a summary over." |
| exit code 1 | Failed (the code goes in the details) |
| stdout / stderr | Output |
| PTY, shell | Terminal |
| core link, socket, daemon | aval: "Connected to aval", "Can't reach aval" |
| worktree | a separate copy of the project |
| MCP server | connected tool: "Tools from other apps"; put "(MCP)" in the details only |
| token count | size or cost, with tokens in the details |
| SHA256SUMS verification failed | "The download didn't match what we published, so nothing was installed." |
| app translocated (macOS) | "macOS is running the app from a temporary place. Move it to Applications, then update." |
| rate limited | "Too many checks for now. Try again in an hour." |
| not writable | "The app can't replace itself here. Move it to Applications." |
| diff | changes (keep "diff" only inside the Review and Git screens) |

Developers use aval desktop, so everyday git words stay: branch, commit, push, merge. Plumbing does not.

## Check
`node design/tools/jargon.mjs <Name> [<Name>…]` lists the jargon it finds in drawn text and in string literals.
- It is an aid, not a gate.
- Fix every hit in UI copy.
- A hit that is a board footnote for the team is fine if it sits on a "For the build:" line.
- Report the hits that remain, with a reason for each.

## Language: Spanish (owner, 2026-12-08; overrides English copy)
The owner asked for the whole design in Spanish. Every string the canvas shows is Spanish:
- UI copy in the window, and the agent's own messages in transcripts;
- board headers and footnotes, scene and theme labels, the tour controls ("Tomar el control", "Repetir"), mock content;
- the note text you report for the canvas.

Write neutral Spanish with "tú". Do not use vosotros, voseo or regional words: say "equipo", not "ordenador" or "computadora". Rules 1–12 above still apply, and so does the permission template, in Spanish.

**These stay as they are:**
- brand and product names: aval, aval desktop, GitHub, Claude Code, Codex…;
- aval command names: guard, notes, relay, decks, skills, hub (each keeps its Spanish sub-line);
- agent names (builder, reviewer), and code, commands, paths, file names and key symbols;
- the git words commit, push, merge and pull request ("branch" becomes "rama").

**Length.** Spanish runs about 25 % longer. Check that every row, button, chip and tab still fits on one line, in both themes. Shorten the wording first. Widen a control only if needed, and never change the board's $preview.

**Footnote prefix.** "For the build:" becomes "Para el desarrollo:".

| English | Spanish |
|---|---|
| Allow · Always allow in this folder · Don't allow | Permitir · Permitir siempre en esta carpeta · No permitir |
| builder wants to run the tests | builder quiere ejecutar los tests |
| Why · Exactly what | Por qué · Lo que hará |
| Show details · Hide details | Ver detalles · Ocultar detalles |
| Cancel · Close · Open · Save · Delete · Remove | Cancelar · Cerrar · Abrir · Guardar · Eliminar · Quitar |
| Copy · Copied · Send · Stop · Try again · Undo | Copiar · Copiado · Enviar · Detener · Reintentar · Deshacer |
| Keep working · Quit · Quit anyway | Seguir trabajando · Salir · Salir de todos modos |
| Update · Restart to update | Actualizar · Reiniciar para actualizar |
| Waiting to start · Working · Waiting for you · Done · Failed · Stopped | Por empezar · Trabajando · Te espera · Terminado · Falló · Detenido |
| helper · step · conversation | ayudante · paso · conversación |
| Settings · notice / toast · notifications | Ajustes · aviso · avisos |
| This conversation is 82% full | Esta conversación está al 82 % |
| Make room · its sub-line | Hacer sitio · "Resume los mensajes antiguos para que el agente pueda seguir." |
| Make room automatically | Hacer sitio automáticamente |
| Continue in a fresh conversation · its sub-line | Seguir en una conversación nueva · "Se lleva un resumen." |
| Output · Terminal | Salida · Terminal |
| Connected to aval · Can't reach aval | Conectado a aval · No se puede conectar con aval |
| a separate copy of the project | una copia aparte del proyecto |
| Tools from other apps | Herramientas de otras apps |
| changes (diff only in Review and Git) | cambios ("diff" only in Review and Git) |
| Esc to close | Esc para cerrar |
| Guard: checks risky commands before they run. | Guard: revisa los comandos arriesgados antes de que se ejecuten. |
| Skills: instructions the agent can load when it needs them. | Skills: instrucciones que el agente carga cuando las necesita. |
| This deletes files. They go to the Trash. · This can't be undone. · This sends data outside your computer. | Esto borra archivos. Van a la Papelera. · No se puede deshacer. · Esto envía datos fuera de tu equipo. |
| Couldn't download the update. Try again in a few minutes. | No se pudo descargar la actualización. Vuelve a intentarlo en unos minutos. |

**Numbers and dates** follow the macOS es-ES format:
- "1.280 × 800 · 240 KB", "3,4 MB", "82 %", "0,42 $";
- "hace 2 min", "ahora mismo", "ayer, 18:40", "8 dic", with a 24-hour clock.

**Check.** jargon.mjs also flags Spanish jargon (subagente, sesión, compactar, ventana de contexto) and English leftovers ("english"). Fix every leftover that is UI copy. Leftovers in code, commands, paths, file names, brands or agent names are fine.
