use aval_desktop::features::workspace::panes::{Plan, plan};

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
