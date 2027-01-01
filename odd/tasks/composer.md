# Composer (#40)

The message box under the transcript: Enter sends, Shift+Enter newline, a queue
while the agent works, Esc twice cancels, `/` menu from `available_commands_update`.

## Goal

Send `session/prompt` and `session/cancel` from a box that follows the issue's
eight scenes. The rules live in core as pure logic; the view only draws them.

## Facts read before planning

- `Session` (app) holds a one-line `composer: String` and sends on Enter; it has no queue,
  no Shift+Enter, no menu. `driver::Command::{Prompt, Cancel}` already reach the ACP client.
- `Transcript::commands` already holds the names of the last `available_commands_update`.
- `i18n` has only `conversation.composer.placeholder` and `.locked`.
- #332 (markdown view) and #333 (hub dialog) are open and touch other files.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| One `Composer` struct in `core/composer.rs`, methods return an `Action` | the view stays a mapper of keys to calls | View-owned flags |
| Queue pops on any turn end, not only `end_turn` | the issue: a cancel keeps the queue and the next sends | Pop only on `end_turn` |
| Offline never pops or sends; the user presses Enter after reconnect | issue: no auto-send | Flush on reconnect |
| Tests in `tests/composer.rs` under `mod composer` | the issue names `composer::empty_text_does_not_send` | Inline tests |

## Tasks (one PR each, under 400 lines)

- [x] **T1** core `composer.rs` with tests. RED first: `composer::empty_text_does_not_send`.
- [x] **T2** app box view: input, send, stop, newline, lock, paste limit; `composer.*` i18n.
- [x] **T2b** queue strip and `/` menu (names only: `Update::Commands` carries no descriptions yet).
- [x] **T3** visual cases for the scenes built, per-case limits, docs/build.md numbers.
- [x] **T4** `@` menu "Archivos": fuzzy search in core (`composer/mention.rs`), file list from `git ls-files`
  (no `ignore` crate in `Cargo.lock`; a folder without git is walked without hidden entries), the
  mention becomes a `resource_link` in `session/prompt`. RED first: `mention::fuzzy_matches_subsequences_and_prefers_the_file_name`.
- [x] **T5** agent and model picker "Agente y modelo" (Ctrl+K), mode chip and list (Shift+Tab, `session/set_mode`), context
  and cost chips only with `usage_update`. Settings holds no agent list (#32 has none): the picker lists a catalogue in core
  (`composer/picker.rs`); only "Modelo predeterminado" rows, no model choice until aval#418 settles it.
- [x] **T6** offline wiring: the session sets the composer offline when the core link drops.
- [x] **T7** command descriptions in the `/` menu if `available_commands_update` carries them.
- [x] **T8** visual cases for the slash, mention, model and offline scenes.
- [x] **T9** the open menus and the chips drawn as the board does and compared with it; the `/` and `@` rows
  scroll to the selected one (they were cut at 256 px while the arrows went on). RED first:
  `conversation_session::the_menu_scrolls_to_the_selected_row`.
- [x] **T10** the 2.4 s orbit around Detener, a static ring with reduced motion. RED first: `composer::stop_ring_{dark,light}`.

## Out of scope

- attachments (#43), the context ring and its card (#42).
- choosing a model and the effort chip: wait for aval#418.
