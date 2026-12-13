//! Where the numbers come from: core's `usage` (7 days per provider) and
//! `aval usage` (per day and the 5-hour block), read together off the UI thread.

use std::path::Path;
use std::sync::Arc;

use aval_desktop_core::usage::{Billing, Block, Day, LimitSource, Provider, Snapshot};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::{ProviderUsage, Usage};
use aval_desktop_protocol::usage_cli::{self, Billing as CliBilling, Report};

/// What one read gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub billing: Billing,
    pub snapshot: Snapshot,
    /// `YYYY-MM-DD`, local.
    pub today: String,
}

/// One blocking read of everything; `Err` is for the log, never the screen.
pub type Fetch = Arc<dyn Fn() -> Result<Data, String> + Send + Sync>;

/// Core's `usage` over a fresh connection.
pub fn from_core(socket: &Path) -> Result<Vec<ProviderUsage>, String> {
    let mut conn = Connection::open(socket).map_err(|e| e.to_string())?;
    conn.call(&Usage {}).map_err(|e| e.to_string())
}

pub fn convert(providers: &[ProviderUsage], report: &Report, today: &str) -> Data {
    let limit_source = |s: &str| match s {
        "status_line" => LimitSource::StatusLine,
        "session_file" => LimitSource::SessionFile,
        _ => LimitSource::None,
    };
    Data {
        billing: match report.billing {
            CliBilling::Subscription => Billing::Subscription,
            CliBilling::Api => Billing::Api,
        },
        snapshot: Snapshot {
            providers: providers
                .iter()
                .map(|p| Provider {
                    name: p.provider.clone(),
                    spend_usd: p.spend_usd,
                    tokens: p.tokens.max(0) as u64,
                    share_percent: p.share_percent,
                    source: limit_source(&p.limit_source),
                })
                .collect(),
            block: report.block.as_ref().map(|b| Block {
                active: b.active,
                remaining_seconds: b.remaining_seconds,
                share_percent: b.share_percent,
            }),
            days: report
                .days
                .iter()
                .map(|d| Day {
                    day: d.key.clone(),
                    tokens: d.total,
                    cost_usd: d.cost_usd,
                })
                .collect(),
        },
        today: today.to_string(),
    }
}

/// The real read: core's socket and the `aval` found in the login environment.
pub fn real(socket: std::path::PathBuf) -> Fetch {
    Arc::new(move || {
        let env = login_env();
        let path = env.get("PATH").cloned().unwrap_or_default();
        let aval = aval_desktop_protocol::spawn::find_aval(None, &path)
            .ok_or_else(|| "aval not found".to_string())?;
        let (providers, report) = std::thread::scope(|scope| {
            let cli = scope.spawn(|| usage_cli::read(&aval, &env).map_err(|e| e.to_string()));
            (
                from_core(&socket),
                cli.join().unwrap_or(Err("reader panicked".into())),
            )
        });
        let today = crate::features::onboarding::scan::today();
        Ok(convert(&providers?, &report?, &today))
    })
}

fn login_env() -> std::collections::HashMap<String, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
    aval_desktop_protocol::spawn::login_env(Path::new(&shell), std::time::Duration::from_secs(5))
        .unwrap_or_else(|| std::env::vars().collect())
}
