//! The destructive dialogs of ModalsDestructive (#47) that have no undo: what each asks and
//! the `aval` arguments its confirm runs. Pure.

/// One thing the user may destroy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destroy {
    /// A secret of the keychain.
    Secret(String),
    /// A test environment back to how it started.
    SandboxReset(String),
    SandboxRemove(String),
    /// The whole install.
    Uninstall,
    /// A copy (backup) written back over what is there.
    Restore(String),
}

impl Destroy {
    /// The arguments of `aval` the confirm runs. The sandbox is `aval dev`: the board's
    /// footnote says `aval sandbox`, which the CLI does not have.
    pub fn args(&self) -> Vec<String> {
        // `--name=N` as one word: a name that starts with a dash stays a value.
        let words: Vec<String> = match self {
            Destroy::Secret(name) => ["secrets", "rm", name].map(String::from).into(),
            Destroy::SandboxReset(name) => ["dev", "reset", &format!("--name={name}")]
                .map(String::from)
                .into(),
            Destroy::SandboxRemove(name) => ["dev", "rm", &format!("--name={name}")]
                .map(String::from)
                .into(),
            Destroy::Uninstall => ["uninstall", "--yes"].map(String::from).into(),
            Destroy::Restore(id) => ["restore", id].map(String::from).into(),
        };
        words
    }

    /// The stem of its i18n keys.
    pub fn stem(&self) -> &'static str {
        match self {
            Destroy::Secret(_) => "secret",
            Destroy::SandboxReset(_) => "reset",
            Destroy::SandboxRemove(_) => "remove",
            Destroy::Uninstall => "uninstall",
            Destroy::Restore(_) => "restore",
        }
    }

    /// What it names: the secret, the environment or the copy.
    pub fn target(&self) -> &str {
        match self {
            Destroy::Secret(n) | Destroy::SandboxReset(n) | Destroy::SandboxRemove(n) => n,
            Destroy::Restore(id) => id,
            Destroy::Uninstall => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_destruction_runs_its_own_command() {
        let args = |d: Destroy| d.args().join(" ");
        assert_eq!(args(Destroy::Secret("JWT".into())), "secrets rm JWT");
        assert_eq!(
            args(Destroy::SandboxReset("t1".into())),
            "dev reset --name=t1"
        );
        assert_eq!(
            args(Destroy::SandboxRemove("t1".into())),
            "dev rm --name=t1"
        );
        assert_eq!(args(Destroy::Uninstall), "uninstall --yes");
        assert_eq!(
            args(Destroy::Restore("20261218".into())),
            "restore 20261218"
        );
    }

    #[test]
    fn a_sandbox_name_that_starts_with_a_dash_stays_a_value() {
        assert_eq!(
            Destroy::SandboxRemove("-x".into()).args(),
            ["dev", "rm", "--name=-x"]
        );
    }

    #[test]
    fn a_target_is_what_it_names_and_uninstall_names_nothing() {
        assert_eq!(Destroy::Secret("JWT".into()).target(), "JWT");
        assert_eq!(Destroy::Uninstall.target(), "");
        assert_eq!(Destroy::Uninstall.stem(), "uninstall");
    }
}
