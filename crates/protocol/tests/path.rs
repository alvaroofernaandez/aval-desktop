use std::path::PathBuf;

use aval_desktop_protocol::path::socket_path;

fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
    move |key| {
        pairs
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
    }
}

#[test]
fn absolute_runtime_dir_holds_the_socket() {
    let got = socket_path(vars(&[
        ("XDG_RUNTIME_DIR", "/run/user/501"),
        ("HOME", "/h"),
    ]));
    assert_eq!(got, Some(PathBuf::from("/run/user/501/aval/core.sock")));
}

#[test]
fn relative_runtime_dir_falls_back_to_the_state_dir() {
    let got = socket_path(vars(&[("XDG_RUNTIME_DIR", "run"), ("HOME", "/h")]));
    assert_eq!(
        got,
        Some(PathBuf::from("/h/.local/state/aval/core/core.sock"))
    );
}

#[test]
fn absolute_state_home_holds_the_socket() {
    let got = socket_path(vars(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")]));
    assert_eq!(got, Some(PathBuf::from("/s/aval/core/core.sock")));
}

#[test]
fn relative_state_home_falls_back_to_home() {
    let got = socket_path(vars(&[("XDG_STATE_HOME", "s"), ("HOME", "/h")]));
    assert_eq!(
        got,
        Some(PathBuf::from("/h/.local/state/aval/core/core.sock"))
    );
}

#[test]
fn no_home_and_no_xdg_has_no_path() {
    assert_eq!(socket_path(vars(&[])), None);
}

#[test]
fn run_files_live_under_the_state_dir() {
    use aval_desktop_protocol::path::runs_dir;
    let got = runs_dir(vars(&[("XDG_STATE_HOME", "/s"), ("HOME", "/h")]));
    assert_eq!(got, Some(PathBuf::from("/s/aval/runs")));
    let got = runs_dir(vars(&[("HOME", "/h")]));
    assert_eq!(got, Some(PathBuf::from("/h/.local/state/aval/runs")));
}
