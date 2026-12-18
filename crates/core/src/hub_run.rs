//! The maintenance dialogs of the hub (#46): the `aval` arguments each one runs,
//! the parsers of what it prints, and the phases a dialog goes through. Pure.

use crate::hub::{Check, Status};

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

/// Reads `aval doctor --json`: an array of `{id, status, message, fixable}`.
pub fn parse_doctor(json: &str) -> Result<Vec<Check>, String> {
    #[derive(serde::Deserialize)]
    struct Row {
        id: String,
        status: String,
        message: String,
        #[serde(default)]
        fixable: bool,
    }
    let rows: Vec<Row> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|r| Check {
            id: r.id,
            status: Status::parse(&r.status),
            message: r.message,
            fixable: r.fixable,
        })
        .collect())
}

/// How `aval update` ended, read off its English output (`LC_ALL=C`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateResult {
    /// Installed `to`; `from` is the copy `--rollback` brings back.
    Updated {
        from: String,
        to: String,
    },
    UpToDate,
    /// SHA256SUMS or the attestation did not match: nothing changed.
    Mismatch,
    /// The doctor failed on the new binary and the previous one is back.
    RolledBack,
    /// A source checkout with uncommitted changes: aval refuses.
    DirtyTree,
    /// `--rollback` brought `version` back.
    RollbackDone {
        version: String,
    },
    /// Anything else: the dialog shows the output.
    Other,
}

pub fn parse_update(output: &str) -> UpdateResult {
    let has = |s: &str| output.contains(s);
    if has("uncommitted changes") {
        return UpdateResult::DirtyTree;
    }
    if has("SHA256SUMS") || has("attestation did not verify") {
        return UpdateResult::Mismatch;
    }
    if has("previous version was restored") {
        return UpdateResult::RolledBack;
    }
    for line in output.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("Updated ")
            && let Some((from, rest)) = rest.split_once(" \u{2192} ")
        {
            // `0.4.3. Undo with…`: the version is the text before ". ".
            let to = rest.split_once(". ").map_or(rest, |(v, _)| v);
            return UpdateResult::Updated {
                from: from.to_string(),
                to: to.trim_end_matches('.').to_string(),
            };
        }
        if let Some(version) = line.strip_prefix("Rolled back to ") {
            return UpdateResult::RollbackDone {
                version: version.trim_end_matches('.').to_string(),
            };
        }
    }
    if has("up to date") {
        return UpdateResult::UpToDate;
    }
    UpdateResult::Other
}

/// One file `aval init` proposes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitFile {
    pub path: String,
    /// It exists already: init never writes it and only shows its patch.
    pub exists: bool,
}

/// What `aval init --dry-run` proposes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InitPlan {
    pub files: Vec<InitFile>,
    /// Paths `.worktreeinclude` copies that `.gitignore` does not cover.
    pub unignored: Vec<String>,
}

impl InitPlan {
    /// The files init would create.
    pub fn creates(&self) -> usize {
        self.files.iter().filter(|f| !f.exists).count()
    }
}

/// Reads the diffs and the warnings `aval init --dry-run` printed (stdout and stderr).
pub fn parse_init(output: &str) -> InitPlan {
    let mut plan = InitPlan::default();
    let mut lines = output.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(rest) = line.strip_prefix("warning: ")
            && let Some((path, _)) = rest.split_once(" goes in .worktreeinclude")
        {
            plan.unignored.push(path.to_string());
            continue;
        }
        let Some(old) = line.strip_prefix("--- ") else {
            continue;
        };
        let Some(path) = lines.peek().and_then(|l| l.strip_prefix("+++ b/")) else {
            continue;
        };
        plan.files.push(InitFile {
            path: path.to_string(),
            exists: old != "/dev/null",
        });
        lines.next();
    }
    plan
}

/// The variable names of a `.env` file, in order. The values are dropped as each
/// line is read: nothing that holds them is returned.
pub fn env_names(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let line = line.strip_prefix("export ").unwrap_or(line);
            let (name, _) = line.split_once('=')?;
            let mut chars = name.chars();
            let first = chars.next()?;
            let valid = (first.is_ascii_alphabetic() || first == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
            valid.then(|| name.to_string())
        })
        .collect()
}

/// Terminal bytes as text: escape sequences and carriage returns go.
pub fn plain_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.next() {
                // CSI: parameters up to a final byte in @..~.
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC: up to BEL or ESC \\.
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\r' => {}
            c => out.push(c),
        }
    }
    out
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
    /// A saved `aval doctor --json` (trimmed): fixable and not.
    const DOCTOR: &str = r#"[
  {"id": "links", "status": "fail", "message": "cannot read install.manifest", "fixable": false},
  {"id": "broken-links", "status": "warn", "message": "3 dangling links", "fixable": true},
  {"id": "skills", "status": "ok", "message": "17 skills have SKILL.md", "fixable": false}
]"#;

    #[test]
    fn a_saved_doctor_sample_reads_into_checks() {
        let checks = parse_doctor(DOCTOR).unwrap();
        assert_eq!(checks.len(), 3);
        assert_eq!(checks[1].id, "broken-links");
        assert_eq!(checks[1].status, Status::Warn);
        assert!(checks[1].fixable);
        assert_eq!(checks[2].status, Status::Ok);
        assert!(parse_doctor("not json").is_err());
    }

    #[test]
    fn update_output_names_how_it_ended() {
        assert_eq!(
            parse_update("Updated 0.4.2 \u{2192} 0.4.3. Undo with: aval update --rollback\n"),
            UpdateResult::Updated {
                from: "0.4.2".into(),
                to: "0.4.3".into()
            }
        );
        assert_eq!(
            parse_update("stable: up to date (0.4.3)"),
            UpdateResult::UpToDate
        );
        assert_eq!(
            parse_update(
                "error: update: the download does not match SHA256SUMS; nothing was changed"
            ),
            UpdateResult::Mismatch
        );
        assert_eq!(
            parse_update("error: the attestation did not verify; nothing was changed"),
            UpdateResult::Mismatch
        );
        assert_eq!(
            parse_update(
                "The doctor failed after the update, so the previous version was restored."
            ),
            UpdateResult::RolledBack
        );
        assert_eq!(
            parse_update(
                "error: update: the repository has uncommitted changes; commit or stash them first"
            ),
            UpdateResult::DirtyTree
        );
        assert_eq!(
            parse_update("Rolled back to 0.4.2.\n"),
            UpdateResult::RollbackDone {
                version: "0.4.2".into()
            }
        );
        assert_eq!(
            parse_update("error: no stable release found"),
            UpdateResult::Other
        );
    }

    #[test]
    fn init_dry_run_lists_new_and_existing_files_and_the_warning() {
        let out = "warning: .env goes in .worktreeinclude but .gitignore does not cover it\n\
--- /dev/null\n+++ b/CLAUDE.md\n@@ -0,0 +1,2 @@\n+# site\n+pnpm test\n\
--- /dev/null\n+++ b/odd/tasks/template.md.tmpl\n@@ -0,0 +1,1 @@\n+--- a/fake\n\
--- a/AGENTS.md\n+++ b/AGENTS.md\n@@ -1,0 +2,1 @@\n+more\n\
dry run: nothing written\n";
        let plan = parse_init(out);
        let file = |path: &str, exists| InitFile {
            path: path.into(),
            exists,
        };
        assert_eq!(
            plan.files,
            [
                file("CLAUDE.md", false),
                file("odd/tasks/template.md.tmpl", false),
                file("AGENTS.md", true)
            ]
        );
        assert_eq!(plan.creates(), 2);
        assert_eq!(plan.unignored, [".env"]);
        assert_eq!(
            parse_init("aval init: nothing to change\n"),
            InitPlan::default()
        );
    }

    #[test]
    fn env_names_keep_names_only() {
        let text = "# comment\nDATABASE_URL=postgres://u:hunter2@h/db\n\nexport REDIS_URL=\"redis://x\"\n bad line\n1X=no\nJWT_SECRET=s3cret\n";
        assert_eq!(env_names(text), ["DATABASE_URL", "REDIS_URL", "JWT_SECRET"]);
        let joined = env_names(text).concat();
        assert!(!joined.contains("hunter2") && !joined.contains("s3cret"));
    }

    #[test]
    fn terminal_bytes_lose_escapes_and_carriage_returns() {
        let bytes = b"\x1b[1mWrite 3 new file(s)? [y/N] \x1b[0my\r\nwrote CLAUDE.md\r\n\x1b]0;title\x07done";
        assert_eq!(
            plain_text(bytes),
            "Write 3 new file(s)? [y/N] y\nwrote CLAUDE.md\ndone"
        );
    }
}
