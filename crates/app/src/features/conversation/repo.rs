//! Which checkout a file is in (#42).

use std::path::Path;

use aval_desktop_core::conversation::changed::Repo;

/// The checkout that holds `path`. A linked worktree shares its repository's store.
pub fn repo_of(path: &Path) -> Option<Repo> {
    path.ancestors().find_map(|dir| {
        let git = dir.join(".git");
        let store = match git.is_dir() {
            true => git,
            // "gitdir: <store>/worktrees/<name>"
            false => {
                let link = std::fs::read_to_string(git).ok()?;
                let at = dir.join(link.strip_prefix("gitdir:")?.trim());
                let worktrees = at.parent().filter(|p| p.ends_with("worktrees"))?;
                worktrees.parent()?.to_path_buf()
            }
        };
        Some(Repo {
            root: dir.into(),
            // git writes the link with the symlinks resolved.
            store: store.canonicalize().unwrap_or(store),
        })
    })
}
