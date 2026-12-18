# Hub shell: header search, nav badges, core build (Part of #46, #47, #12)

Boards: HubOverview, HubGuard, HubSecrets, HubRelay, HubNotes, HubSkills, Decks.
The shell (#46) drew none of three things the boards show on every page.

## Facts

- Header search: 260x30 field "Buscar en aval", right of the title. Filters the nav.
- Nav badges are warn pills: Resumen "N por arreglar", Secretos "N te espera",
  Decks "N desfasado". Guard "1 te espera" has no source in what Guard reads today: skipped.
- Version line: `versión {CARGO_PKG_VERSION} · aval-desktop`. Workspace version is
  `0.0.0` until a release bumps `Cargo.toml` (release.yml checks it equals the tag),
  so 0.0.0 is the true value. Missing: the core build from `hello`.

## Tasks

1. RED then GREEN in `crates/core/src/hub.rs`: `find(query, label)` (blank = all pages,
   case-insensitive substring) and `badge(...)` counting from loads the pages already
   hold (none while Loading/Failed/Unsupported or zero).
2. i18n es+en: `hub.search`, `hub.badge.{todo,waits,stale}.{one,other}`, `hub.version_line_core`.
3. Shell: search field in the header (click or Cmd-F focuses; typing filters; Enter opens the
   first match; Esc clears first, then closes), badges on the rows, core build in the version line.
4. Gates: fmt, clippy, tests, visual, check-docs.

## Out

Guard badge (no source); Cmd-K hint (Cmd-K is the app palette).
