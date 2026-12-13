//! The plan view is read-only by construction: its source has no tick control
//! and no call that writes a file.

use std::path::Path;

const FORBIDDEN: &[&str] = &[
    "Role::CheckBox",
    "Role::Switch",
    "Checkbox",
    "fs::write",
    "File::create",
    "OpenOptions",
    "fs::remove",
    "fs::rename",
    "fs::copy",
];

fn violations(dirs: &[&Path]) -> Vec<String> {
    let mut found = Vec::new();
    for dir in dirs {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                if let Some(bad) = FORBIDDEN.iter().find(|f| line.contains(**f)) {
                    found.push(format!("{}:{}: {bad}", path.display(), n + 1));
                }
            }
        }
    }
    found
}

#[test]
fn plan_view_has_no_tick_control() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/features/plan");
    assert_eq!(violations(&[&root]), Vec::<String>::new());
}

#[test]
fn the_scan_sees_a_forbidden_call() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("x.rs"),
        "fn a() { std::fs::write(p, b); }\n",
    )
    .unwrap();
    assert_eq!(violations(&[dir.path()]).len(), 1);
}
