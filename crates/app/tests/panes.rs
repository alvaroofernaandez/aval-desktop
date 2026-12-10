use aval_desktop::features::workspace::panes::{Plan, plan, reopen};
use aval_desktop_protocol::link::LinkState;
use std::time::Duration;

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

#[test]
fn plan_keeps_opens_and_drops() {
    assert_eq!(
        plan(&ids(&["t1", "t2"]), &ids(&["t2", "t3"])),
        Plan {
            open: ids(&["t3"]),
            drop: ids(&["t1"])
        }
    );
    assert_eq!(plan(&ids(&["t1"]), &ids(&["t1"])), Plan::default());
    assert_eq!(plan(&ids(&[]), &ids(&["t1", "t1"])).open, ids(&["t1"]));
}

/// Views do not reconnect: core stopped, their streams ended. When the link is
/// ready again they open anew, replay from seq 0 and send their size.
#[test]
fn views_reopen_when_the_link_comes_back() {
    let retry = LinkState::Reconnecting {
        retry_in: Duration::from_secs(1),
    };
    assert!(reopen(&retry, &LinkState::Ready));
    assert!(reopen(&LinkState::Connecting, &LinkState::Ready));
    assert!(
        !reopen(&LinkState::Ready, &LinkState::Ready),
        "a new tree only"
    );
    assert!(!reopen(&LinkState::Ready, &retry));
}
