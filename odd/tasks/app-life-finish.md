# App life: finishing what the window does not do yet (#37)

Issue #37. Board: `design/canvas/AppLife.dc.html`. Builds on
`odd/tasks/app-life.md` and `odd/tasks/app-life-update.md`.

## Audit (acceptance criteria against main b3da166)

| Criterion | State | Evidence |
| --- | --- | --- |
| core `app_life` tests | met | `crates/core/tests/app_life.rs` |
| Cmd+Q with a working agent: dialog, Cancel focused, Enter safe, Salir keeps terminals | met | `tests/host.rs` quit tests, `window.rs` menu + `on_window_should_close`, `app.quit` in the keymap |
| Quit with nothing running: no dialog (key, menu, close button) | met | `settle_quit`, `window.rs` |
| Closing a working agent pane asks, "Detener y cerrar" kills | met for `pane.close` only | `guard_close`; **tab close (button and `tab.close`) calls `close_pane` directly: no dialog** |
| Cmd+Alt+T reopens the last closed pane; empty is disabled | met for a stopped pane; **a pane closed with no dialog (idle) never reaches the stack and shows no toast** | `dialog_activate` pushes only after a dialog |
| Update pill, four states, skip | met | PR #145 |
| Checksum mismatch | met | PR #145 |
| Missing cwd: card for an agent tab, notice for a terminal | **partly**: the card shows only when reopening a closed pane; the terminal notice (`app_life.folder.notice`) is shown nowhere | `open_closed` is the only caller of `resolve_folder` |
| No literal in `features/app_life/`, visual check | met (dialog board comparison not possible, see app-life-update.md) | |
| Palette entry "Reabrir el panel cerrado", Ajustes > App | met | `can_reopen` in the key context; `Section::App` |

## What is left

1. **Closing records the pane.** Any pane closed through core (idle agent,
   terminal, tab close) lands on the closed stack and raises the 6 s toast once
   core answers `Done`. One place: `settled` for `Cmd::Close`.
2. **Closing a tab asks when a working agent is in it.** One probe for the
   tab's panes; if any works, one dialog ("Detener y cerrar"), else close.
   Pure rule in core: `close_panes`.
3. **Missing folder when opening.** A new tab or split whose source folder is
   gone opens in the workspace folder and shows the terminal notice. An agent
   tab shown with a missing folder shows the card.

## Split (chained PRs under about 400 changed lines)

- **A `feat/app-life-08-close`**: items 1 and 2.
- **B `feat/app-life-09-folder`**: item 3, based on A.

## Decisions

| We decided | Because | Instead of |
| --- | --- | --- |
| Record the closed pane on core's `Done`, from a stash taken when the call is sent | The tree changes before the reply arrives; a refused close must leave nothing to reopen | Pushing before the call |
| Closing a tab with a working agent stops all of its panes with `children` | The dialog said "Detener y cerrar" for the tab | A dialog per pane |
| Keep dialog + `pane.close` flow unchanged | Already tested | Rewriting it |

## Verify

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, `cargo test -p aval-desktop --test visual`,
`scripts/check-docs.sh`.

## Result

- PR A (`feat/app-life-08-close`): items 1 and 2 done. `close_panes` is in core;
  the closed pane is recorded from a stash in `Guard.closing` when core answers `Done`.
- PR B (`feat/app-life-09-folder`): item 3 done. A new tab or split from a gone
  folder starts in the workspace folder with the notice (6 s, bottom of the
  window); an agent tab shown with a gone folder asks once (card as a dialog:
  Reintentar, Nueva conversación en el espacio de trabajo, Cerrar pestaña).
- Deviation: the card is the dialog host's card, not drawn inside the tab body.
- Not verified: the visual match with the `AppLife` board for the notice and
  card; real core; Linux (host cases run on macOS only).
