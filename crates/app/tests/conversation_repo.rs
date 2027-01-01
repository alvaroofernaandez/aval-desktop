//! Which checkout a changed file is in (#42), over folders made by hand.

use std::fs;

use aval_desktop::features::conversation::repo::repo_of;

/// A helper's worktree is another root of the same repository, even inside it; a
/// repository of its own is not, and no repository is none.
#[test]
fn a_worktree_shares_the_store_of_its_repository() {
    let dir = tempfile::tempdir().unwrap();
    let (main, other) = (dir.path().join("main"), dir.path().join("other"));
    let copy = main.join(".claude/worktrees/a");
    for d in [
        main.join(".git/worktrees/a"),
        main.join("src"),
        other.join(".git"),
        copy.join("docs"),
    ] {
        fs::create_dir_all(d).unwrap();
    }
    let link = format!("gitdir: {}\n", main.join(".git/worktrees/a").display());
    fs::write(copy.join(".git"), link).unwrap();

    let home = repo_of(&main.join("src/gone.rs")).expect("the project");
    assert_eq!(home.root, main);
    let helper = repo_of(&copy.join("docs/n.md")).expect("the worktree");
    assert_eq!((helper.root, helper.store), (copy, home.store.clone()));
    assert_ne!(repo_of(&other).expect("the other").store, home.store);
    assert_eq!(repo_of(dir.path()), None);
}
