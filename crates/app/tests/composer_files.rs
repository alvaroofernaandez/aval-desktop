use std::fs;
use std::path::Path;
use std::process::Command;

use aval_desktop::features::composer::files::list;

fn write(root: &Path, rel: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "x").unwrap();
}

#[test]
fn a_git_folder_lists_its_files_without_the_ignored_ones() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let init = Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status();
    assert!(init.unwrap().success());
    write(root, ".gitignore");
    fs::write(root.join(".gitignore"), "build/\n*.log\n").unwrap();
    for f in ["src/main.rs", "README.md", "build/out.bin", "run.log"] {
        write(root, f);
    }
    assert_eq!(list(root), [".gitignore", "README.md", "src/main.rs"]);
}

#[test]
fn a_folder_without_git_lists_its_files_but_not_hidden_ones() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for f in [
        "src/main.rs",
        "README.md",
        ".git/config",
        "node_modules/a/b.js",
    ] {
        write(root, f);
    }
    assert_eq!(list(root), ["README.md", "src/main.rs"]);
}
