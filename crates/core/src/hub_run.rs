//! The maintenance dialogs of the hub (#46): the `aval` arguments each one runs,
//! the parsers of what it prints, and the phases a dialog goes through. Pure.

/// Where `aval secrets push dokploy` sends to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Env {
    Dev,
    Prod,
}

/// What `aval update` is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateOp {
    /// `--check`: says whether there is a newer version, changes nothing.
    Check,
    /// `--dry-run`: the source-checkout preview.
    DryRun,
    Install,
    /// `--rollback`: back to the copy kept before the last update.
    Rollback,
}

fn own(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// Reparar: `aval doctor --fix`.
pub fn repair() -> Vec<String> {
    own(&["doctor", "--fix"])
}

/// The preview of Reparar: `aval doctor --json`.
pub fn doctor_json() -> Vec<String> {
    own(&["doctor", "--json"])
}

/// Pasar un .env al Llavero: `aval secrets import [FILE]`. A path that starts
/// with `-` gets `./` so the CLI never reads it as a flag.
pub fn import_env(file: Option<&str>) -> Vec<String> {
    let mut args = own(&["secrets", "import"]);
    if let Some(file) = file {
        args.push(match file.starts_with('-') {
            true => format!("./{file}"),
            false => file.to_string(),
        });
    }
    args
}

/// Aplicar lecciones: `aval insights --apply`.
pub fn apply_lessons() -> Vec<String> {
    own(&["insights", "--apply"])
}

/// Preparar un proyecto: `aval init`, or `aval init --dry-run` for the preview.
pub fn init(dry_run: bool) -> Vec<String> {
    match dry_run {
        true => own(&["init", "--dry-run"]),
        false => own(&["init"]),
    }
}

/// Aplicar ajustes: `aval sync`.
pub fn sync() -> Vec<String> {
    own(&["sync"])
}

/// Actualizar on `channel` (`stable` or `main`). `--rollback` and the source
/// checkout's `--dry-run` take no channel.
pub fn update(op: UpdateOp, channel: &str) -> Vec<String> {
    match op {
        UpdateOp::Check => own(&["update", "--check", "--channel", channel]),
        UpdateOp::DryRun => own(&["update", "--dry-run"]),
        UpdateOp::Install => own(&["update", "--channel", channel]),
        UpdateOp::Rollback => own(&["update", "--rollback"]),
    }
}

/// Enviar secretos a Dokploy. The values go as `--flag=value`, so a value that
/// starts with `-` stays a value.
pub fn dokploy(url: &str, app: &str, env: Option<Env>) -> Vec<String> {
    let mut args = own(&["secrets", "push", "dokploy"]);
    args.push(format!("--url={url}"));
    args.push(format!("--app={app}"));
    if let Some(env) = env {
        args.push(
            match env {
                Env::Dev => "--env=dev",
                Env::Prod => "--env=prod",
            }
            .to_string(),
        );
    }
    args
}

/// How a run of the runner ended. A Tty run has all its text in `stdout`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// None when the process was killed by a signal or could not start.
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }

    /// What "Ver detalles" shows: stdout, then stderr.
    pub fn output(&self) -> String {
        format!("{}{}", self.stdout, self.stderr)
    }
}

/// The three phases of a maintenance dialog; the result is `Done` or `Failed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Preview,
    Running,
    Done(Outcome),
    Failed(Outcome),
}

impl Phase {
    /// The confirm button: a preview starts running; any other phase stays.
    pub fn start(self) -> Phase {
        match self {
            Phase::Preview => Phase::Running,
            other => other,
        }
    }

    /// The run ended: exit 0 is `Done`, anything else `Failed`. Only a running
    /// dialog finishes.
    pub fn finish(self, outcome: Outcome) -> Phase {
        match self {
            Phase::Running if outcome.ok() => Phase::Done(outcome),
            Phase::Running => Phase::Failed(outcome),
            other => other,
        }
    }

    /// Whether the page reads its data again: only after exit 0.
    pub fn rereads(&self) -> bool {
        matches!(self, Phase::Done(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit(code: Option<i32>) -> Outcome {
        Outcome {
            code,
            stdout: "out\n".into(),
            stderr: "err\n".into(),
        }
    }

    #[test]
    fn a_dialog_goes_preview_running_then_done_or_failed() {
        let running = Phase::Preview.start();
        assert_eq!(running, Phase::Running);
        assert_eq!(running.clone().start(), Phase::Running, "no second start");
        let done = running.clone().finish(exit(Some(0)));
        assert_eq!(done, Phase::Done(exit(Some(0))));
        assert!(done.rereads(), "exit 0 re-reads");
        let failed = running.finish(exit(Some(1)));
        assert_eq!(failed, Phase::Failed(exit(Some(1))));
        assert!(!failed.rereads(), "a failure does not");
        assert_eq!(
            Phase::Running.finish(exit(None)),
            Phase::Failed(exit(None)),
            "a signal is a failure"
        );
        assert_eq!(Phase::Preview.finish(exit(Some(0))), Phase::Preview);
    }

    #[test]
    fn the_details_show_stdout_then_stderr() {
        assert_eq!(exit(Some(1)).output(), "out\nerr\n");
        assert!(exit(Some(0)).ok() && !exit(Some(2)).ok() && !exit(None).ok());
        let tty = Outcome {
            code: Some(0),
            stdout: "all".into(),
            stderr: String::new(),
        };
        assert_eq!(tty.output(), "all");
    }

    #[test]
    fn each_dialog_runs_its_aval_command() {
        assert_eq!(repair(), ["doctor", "--fix"]);
        assert_eq!(doctor_json(), ["doctor", "--json"]);
        assert_eq!(apply_lessons(), ["insights", "--apply"]);
        assert_eq!(init(true), ["init", "--dry-run"]);
        assert_eq!(init(false), ["init"]);
        assert_eq!(sync(), ["sync"]);
    }

    #[test]
    fn import_takes_an_optional_file_that_never_reads_as_a_flag() {
        assert_eq!(import_env(None), ["secrets", "import"]);
        assert_eq!(
            import_env(Some("/p/.env")),
            ["secrets", "import", "/p/.env"]
        );
        assert_eq!(
            import_env(Some("-x.env")),
            ["secrets", "import", "./-x.env"]
        );
    }

    #[test]
    fn update_names_its_channel_except_for_rollback_and_dry_run() {
        assert_eq!(
            update(UpdateOp::Check, "stable"),
            ["update", "--check", "--channel", "stable"]
        );
        assert_eq!(
            update(UpdateOp::Install, "main"),
            ["update", "--channel", "main"]
        );
        assert_eq!(
            update(UpdateOp::Rollback, "stable"),
            ["update", "--rollback"]
        );
        assert_eq!(update(UpdateOp::DryRun, "main"), ["update", "--dry-run"]);
    }

    #[test]
    fn dokploy_passes_values_glued_to_their_flags() {
        assert_eq!(
            dokploy("https://d.example.dev", "app-1", Some(Env::Prod)),
            [
                "secrets",
                "push",
                "dokploy",
                "--url=https://d.example.dev",
                "--app=app-1",
                "--env=prod"
            ]
        );
        assert_eq!(
            dokploy("https://d", "-a", None),
            ["secrets", "push", "dokploy", "--url=https://d", "--app=-a"]
        );
    }
}
