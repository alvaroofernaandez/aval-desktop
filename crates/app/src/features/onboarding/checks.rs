//! The four checks of step 1, run for real: find `aval`, read its version,
//! say `hello` and time it.

use std::collections::HashMap;
use std::path::Path;

use std::time::Instant;

use aval_desktop_core::onboarding::{self, Check, CheckState, Failure, Value, Version};
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::{aval_version, spawn};

/// What the checks look at.
pub struct Inputs<'a> {
    /// `core.aval_path`, when the person chose one.
    pub pinned: Option<&'a Path>,
    /// The `PATH` of the login shell.
    pub path: &'a str,
    /// The login environment `aval version` runs with.
    pub env: &'a HashMap<String, String>,
    pub socket: &'a Path,
}

pub fn run(inputs: &Inputs) -> Check {
    let mut check = Check {
        rows: [
            CheckState::Skipped,
            CheckState::Skipped,
            CheckState::Skipped,
            CheckState::Skipped,
        ],
    };
    let found = spawn::find_aval(inputs.pinned, inputs.path).filter(|p| p.is_file());
    let Some(aval) = found else {
        check.rows[0] = CheckState::Fail(Failure::NotFound);
        return check;
    };
    check.rows[0] = CheckState::Ok(Value::Installed {
        source: onboarding::source(&aval, inputs.pinned.is_some()),
        path: aval.display().to_string(),
    });
    check.rows[1] = version_row(&aval, inputs.env);
    hello_rows(inputs.socket, &mut check);
    check
}

fn version_row(aval: &Path, env: &HashMap<String, String>) -> CheckState {
    let Ok(read) = aval_version::read(aval, env) else {
        return CheckState::Fail(Failure::Unreadable);
    };
    match onboarding::version_check(&read.text) {
        Version::Old(_) => CheckState::Fail(Failure::TooOld),
        Version::Dev => CheckState::Ok(Value::Version("dev".into())),
        Version::Current => {
            let v = onboarding::parse_semver(&read.text).expect("a current version has a number");
            CheckState::Ok(Value::Version(format!(
                "{}.{}.{}",
                v.major, v.minor, v.patch
            )))
        }
    }
}

/// The `hello` and its round trip fill rows 2 and 3.
fn hello_rows(socket: &Path, check: &mut Check) {
    let started = Instant::now();
    match Connection::open(socket) {
        Ok(_) => {
            let ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            check.rows[2] = CheckState::Ok(Value::Yes);
            check.rows[3] = CheckState::Ok(Value::Responds(onboarding::responds(ms)));
        }
        Err(ClientError::Core(e)) if e.code == ErrorCode::Version => {
            check.rows[2] = CheckState::Fail(Failure::TooOld);
        }
        Err(ClientError::Core(_) | ClientError::Protocol(_)) => {
            check.rows[2] = CheckState::Fail(Failure::Refused);
        }
        Err(ClientError::Io(_)) => check.rows[3] = CheckState::Fail(Failure::Unreachable),
    }
}
