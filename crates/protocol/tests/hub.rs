use std::path::PathBuf;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::types::{
    BackupsLs, DecksCheck, DecksGet, DecksLs, DevLs, DoctorRun, GuardLevels, GuardWhy,
    HistorySearch, HooksLs, LessonsLs, MemorySearch, MemoryStatus, NotesLs, PlanLs, RelayLog,
    RelayNoteSet, RelayStatus, SecretsLs, UpdateCheck,
};

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

#[test]
fn hello_keeps_the_build_and_doctor_run_lists_the_checks() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-reads")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().build.as_deref(), Some("main-8f7b3c5"));
    let checks = conn.call(&DoctorRun {}).unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[1].id, "broken-links");
    assert_eq!(checks[1].status, "warn");
    assert!(checks[1].fixable);
}

#[test]
fn an_older_core_has_no_build_and_doctor_run_can_be_internal() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-reads-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().build, None);
    match conn.call(&DoctorRun {}) {
        Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::Internal),
        other => panic!("{other:?}"),
    }
}

#[test]
fn core_serves_started_the_update_check_and_the_hooks() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-core")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(
        conn.hello().started.as_deref(),
        Some("2026-12-18T08:00:00Z")
    );
    let served = |c: &Connection, m: &str| c.hello().methods.iter().any(|x| x == m);
    assert!(served(&conn, "hooks.ls") && served(&conn, "update.check"));
    let update = conn.call(&UpdateCheck {}).unwrap();
    assert_eq!(update.latest.as_deref(), Some("0.8.0"));
    assert_eq!(update.channel, "stable");
    let hooks = conn
        .call(&HooksLs {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(hooks.len(), 2);
    assert_eq!(hooks[0].source, "user");
    assert_eq!(hooks[1].kind, "prompt");
    assert_eq!(hooks[1].matcher, "");
    assert!(conn.call(&HooksLs::default()).unwrap().is_empty());
}

#[test]
fn an_older_core_has_no_started_and_refuses_the_new_methods() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-core-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().started, None);
    assert_eq!(conn.hello().methods, ["doctor.run", "hello"]);
    for result in [
        conn.call(&UpdateCheck {}).map(|_| ()),
        conn.call(&HooksLs::default()).map(|_| ()),
    ] {
        match result {
            Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn relay_status_decodes_every_key_and_the_ones_core_leaves_out() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-relay")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let st = conn
        .call(&RelayStatus {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert!(st.enabled && st.paused);
    assert_eq!((st.window, st.relays), (233_000, 7));
    assert_eq!(
        (st.runtime.as_str(), st.tier.as_str(), st.source.as_str()),
        ("claude-code", "T0", "exact")
    );
    assert_eq!(st.err_pct, 0.8);
    assert_eq!(st.repo.as_deref(), Some("/work/repo"));
    let last = st.last.unwrap();
    assert_eq!(last.trigger, "boundary-commit");
    assert_eq!((last.tokens_before, last.tokens_after), (91_000, 5_000));
    let bare = conn.call(&RelayStatus::default()).unwrap();
    assert!(!bare.enabled && !bare.paused);
    assert!(bare.repo.is_none() && bare.last.is_none());
    assert_eq!(st.note.as_deref(), Some("on"));
    assert_eq!(bare.note, None);
    let set = conn.call(&RelayNoteSet { on: false }).unwrap();
    assert_eq!(set.note, "off");
}

#[test]
fn an_older_core_has_no_note_and_refuses_relay_note_set() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-relay-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.call(&RelayStatus::default()).unwrap().note, None);
    match conn.call(&RelayNoteSet { on: true }) {
        Err(ClientError::Core(e)) => {
            assert_eq!(e.code, ErrorCode::BadRequest);
            assert!(e.message.contains("relay.note.set"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn relay_log_decodes_the_measured_fields_when_present() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-relay-log")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let rows = conn
        .call(&RelayLog {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].trigger, "boundary-commit");
    assert_eq!(
        (rows[0].tokens_before, rows[0].tokens_after),
        (91_000, 5_000)
    );
    assert_eq!(rows[0].relay_ms, Some(800));
    assert_eq!(rows[0].freed_pct, Some(95));
    let q = rows[0].quality.as_ref().unwrap();
    assert_eq!((q.calls, q.rereads, q.repeats), (4, 1, 0));
    assert_eq!(
        (rows[1].relay_ms, rows[1].freed_pct, rows[1].quality.clone()),
        (None, None, None)
    );
    assert!(conn.call(&RelayLog::default()).unwrap().is_empty());
}

#[test]
fn core_lists_backups_and_sandboxes() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-backups")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let rows = conn.call(&BackupsLs {}).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].origin.as_deref(), Some("sync"));
    assert_eq!(
        (rows[0].size, rows[0].paths.as_slice()),
        (Some(42), ["/h/.zshrc".to_string()].as_slice())
    );
    assert!(rows[0].pinned && rows[1].failed);
    assert_eq!(rows[1].reason.as_deref(), Some("disk full"));
    assert_eq!(
        (rows[2].legacy, rows[2].size, rows[2].paths.len()),
        (true, None, 0)
    );
    let sandboxes = conn.call(&DevLs {}).unwrap();
    assert_eq!(sandboxes.len(), 2);
    assert_eq!(
        (sandboxes[0].name.as_str(), sandboxes[0].ready),
        ("try", true)
    );
    assert!(!sandboxes[1].ready);
}

#[test]
fn an_older_core_refuses_backups_and_dev_ls() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-backups-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    for result in [
        conn.call(&BackupsLs {}).map(|_| ()),
        conn.call(&DevLs {}).map(|_| ()),
    ] {
        match result {
            Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn guard_levels_decodes_the_rules_and_every_optional_field() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-guard")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let g = conn
        .call(&GuardLevels {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(g.rules.len(), 2);
    assert_eq!(g.rules[1].layer, "project");
    assert_eq!(g.preset.as_deref(), Some("balanced"));
    assert_eq!(g.protected[0].glob, "/work/aval/private/**");
    assert_eq!(g.allowed, ["cargo clean && cargo build"]);
    let last = g.last.unwrap();
    assert_eq!((last.rule.as_str(), last.exact), ("pipe-to-shell", true));
    let bare = conn.call(&GuardLevels::default()).unwrap();
    assert_eq!(bare.rules.len(), 1);
    assert!(bare.preset.is_none() && bare.protected.is_empty() && bare.last.is_none());
}

#[test]
fn guard_why_decodes_a_verdict_and_the_bare_allow() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-guard-why")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let v = conn
        .call(&GuardWhy {
            cwd: Some("/work/repo".into()),
            command: "git push --force".into(),
        })
        .unwrap();
    assert_eq!(v.decision, "ask");
    assert_eq!(v.rule.as_deref(), Some("git-force-push"));
    assert_eq!(v.level.as_deref(), Some("ask"));
    assert_eq!(v.layer.as_deref(), Some("global"));
    assert!(!v.allowed);
    let passed = conn
        .call(&GuardWhy {
            cwd: None,
            command: "docker system prune -f".into(),
        })
        .unwrap();
    assert_eq!(passed.decision, "allow");
    assert!(passed.allowed && passed.rule.is_some());
    let none = conn
        .call(&GuardWhy {
            cwd: None,
            command: "ls".into(),
        })
        .unwrap();
    assert_eq!(none.decision, "allow");
    assert!(none.rule.is_none() && none.level.is_none() && !none.allowed);
    match conn.call(&GuardWhy {
        cwd: None,
        command: String::new(),
    }) {
        Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
        other => panic!("{other:?}"),
    }
}

#[test]
fn secrets_ls_decodes_entries_and_names_without_a_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-secrets")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let s = conn
        .call(&SecretsLs {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(s.entries.len(), 2);
    assert_eq!(s.entries[0].env.as_deref(), Some("prod"));
    assert_eq!(s.entries[1].reason.as_deref(), Some("agent asked"));
    assert_eq!(
        s.entries[0].last_used.as_deref(),
        Some("2026-12-17T10:00:00Z")
    );
    let target = s.dokploy.unwrap();
    assert_eq!(
        (target.url.as_str(), target.app.as_str()),
        ("https://dokploy.example.com", "app-1")
    );
    assert_eq!(target.pushed.as_deref(), Some("2026-12-18T12:40:00Z"));
    let bare = conn.call(&SecretsLs::default()).unwrap();
    assert_eq!(
        (bare.names.as_slice(), bare.entries.len()),
        (&["A".to_string()][..], 0)
    );
}

#[test]
fn decks_ls_and_plan_ls_decode_the_deck_state_of_each_plan() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-decks")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let cwd = "/work/repo".to_string();
    let decks = conn.call(&DecksLs { cwd: cwd.clone() }).unwrap();
    assert_eq!(decks.len(), 2);
    assert_eq!(decks[0].built.as_deref(), Some("2026-12-18T10:00:00Z"));
    assert!(decks[0].stale && decks[1].pdf.is_none() && decks[1].built.is_none());
    let plans = conn.call(&PlanLs { cwd }).unwrap();
    assert_eq!(plans[0].file, "odd/tasks/a.md");
    assert_eq!(
        (plans[0].deck.state.as_str(), plans[0].deck.slides),
        ("stale", Some(7))
    );
    assert_eq!(plans[1].deck.slides, None);
}

#[test]
fn decks_get_decodes_the_slides_with_absent_fields_and_a_bad_spec_is_bad_request() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-decks-get")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let cwd = "/work/repo".to_string();
    let deck = conn
        .call(&DecksGet {
            cwd: cwd.clone(),
            name: "a".into(),
        })
        .unwrap();
    assert_eq!(deck.name, "a");
    assert_eq!(deck.slides.len(), 2);
    let cover = &deck.slides[0];
    assert_eq!(
        (cover.layout.as_str(), cover.lede.as_deref()),
        ("cover", Some("One line"))
    );
    assert!(cover.eyebrow.is_none() && cover.items.is_empty());
    let item = &deck.slides[1].items[1];
    assert_eq!(
        (
            item.text.as_deref(),
            item.tag.as_deref(),
            item.tone.as_deref()
        ),
        (None, Some("t"), None)
    );
    let err = conn
        .call(&DecksGet {
            cwd,
            name: "bad".into(),
        })
        .unwrap_err();
    let ClientError::Core(e) = err else {
        panic!("expected a core error");
    };
    assert_eq!(e.code, ErrorCode::BadRequest);
    assert_eq!(e.message, "slide 1 must be a cover");
}

#[test]
fn decks_check_decodes_the_problems_a_valid_deck_and_an_unknown_name() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-decks-check")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let ask = |name: &str| DecksCheck {
        cwd: "/work/repo".into(),
        name: name.into(),
    };
    let found = conn.call(&ask("bad")).unwrap().problems;
    assert_eq!(
        found
            .iter()
            .map(|p| (p.slide, p.text.as_str()))
            .collect::<Vec<_>>(),
        [
            (0, "title is empty"),
            (4, "steps: 6 items, the maximum is 5")
        ]
    );
    assert!(conn.call(&ask("good")).unwrap().problems.is_empty());
    let ClientError::Core(e) = conn.call(&ask("nope")).unwrap_err() else {
        panic!("expected a core error");
    };
    assert_eq!(e.code, ErrorCode::NotFound);
}

#[test]
fn memory_search_decodes_the_hits_with_and_without_a_date_and_an_empty_result() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-memory")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let hits = conn
        .call(&MemorySearch {
            query: "reconexión".into(),
            kind: Some("decision".into()),
            limit: Some(20),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].kind, "decision");
    assert_eq!(hits[0].topic_key.as_deref(), Some("link/backoff"));
    assert_eq!(hits[0].created_at.as_deref(), Some("2026-12-07T10:00:00Z"));
    assert_eq!(
        (hits[1].scope.as_str(), hits[1].created_at.as_deref()),
        ("personal", None)
    );
    let none = conn
        .call(&MemorySearch {
            query: "nada".into(),
            ..Default::default()
        })
        .unwrap();
    assert!(none.is_empty());
}

#[test]
fn memory_status_names_the_store_and_leaves_it_out_without_a_backend() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-memory-status")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let with = conn.call(&MemoryStatus {}).unwrap();
    assert!(with.backend);
    assert_eq!(with.store.as_deref(), Some("engram"));
    let without = conn.call(&MemoryStatus {}).unwrap();
    assert!(!without.backend);
    assert_eq!(without.store, None);
}

#[test]
fn an_older_core_refuses_memory_status() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-memory-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    match conn.call(&MemoryStatus {}) {
        Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
        other => panic!("{other:?}"),
    }
}

#[test]
fn notes_ls_and_lessons_ls_decode_what_core_sends() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-notes")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let notes = conn
        .call(&NotesLs {
            cwd: "/work/repo".into(),
        })
        .unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(
        (notes[0].date.as_str(), notes[0].kind.as_str()),
        ("2026-12-07", "next")
    );
    assert_eq!(
        notes[0].evidence.as_deref(),
        Some("odd/tasks/decisions-ui.md")
    );
    assert_eq!(notes[1].evidence, None);
    let lessons = conn.call(&LessonsLs {}).unwrap();
    assert_eq!(lessons[0].name, "git-push-guard");
    assert_eq!(lessons[0].commands, ["git push"]);
    assert!(lessons[0].paths.is_empty());
}

#[test]
fn an_older_core_refuses_notes_ls() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-notes-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    match conn.call(&NotesLs {
        cwd: "/work/repo".into(),
    }) {
        Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
        other => panic!("{other:?}"),
    }
}

#[test]
fn decks_build_sends_its_steps_the_problems_in_data_and_plain_errors_without() {
    use aval_desktop_protocol::events::Event;
    use aval_desktop_protocol::types::DecksBuild;
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-decks-build")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let ask = |name: &str| DecksBuild {
        cwd: "/work/repo".into(),
        name: name.into(),
    };
    let built = conn.call(&ask("a")).unwrap();
    assert_eq!(built.pdf, "/work/repo/docs/decks/a.pdf");
    let core_err = |e: ClientError| match e {
        ClientError::Core(e) => e,
        other => panic!("expected a core error, got {other:?}"),
    };
    let e = core_err(conn.call(&ask("bad")).unwrap_err());
    assert_eq!(e.code, ErrorCode::BadRequest);
    let found = aval_desktop_protocol::types::build_problems(&e);
    assert_eq!(
        found
            .iter()
            .map(|p| (p.slide, p.text.as_str()))
            .collect::<Vec<_>>(),
        [(0, "title is empty"), (3, "slide 3 overflows its margins")]
    );
    let data = e.data.expect("problems in data");
    assert_eq!(data["problems"][1]["slide"], 3);
    assert_eq!(data["problems"][0]["text"], "title is empty");
    let busy = core_err(conn.call(&ask("busy")).unwrap_err());
    assert!(aval_desktop_protocol::types::build_problems(&busy).is_empty());
    assert_eq!((busy.code, busy.data), (ErrorCode::BadRequest, None));
    let none = core_err(conn.call(&ask("nobrowser")).unwrap_err());
    assert_eq!((none.code, none.data), (ErrorCode::Internal, None));
    let steps: Vec<_> = conn
        .events()
        .iter()
        .take(6)
        .map(|v| match serde_json::from_value(v).unwrap() {
            Event::DeckProgress { name, step, pdf } => (name, step, pdf),
            other => panic!("expected deck.progress, got {other:?}"),
        })
        .collect();
    let seen: Vec<_> = steps
        .iter()
        .map(|(n, s, _)| (n.as_str(), s.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            ("a", "validate"),
            ("a", "render"),
            ("a", "layout"),
            ("a", "print"),
            ("a", "done"),
            ("bad", "validate")
        ]
    );
    assert_eq!(steps[4].2.as_deref(), Some("/work/repo/docs/decks/a.pdf"));
    assert_eq!(steps[0].2, None);
}

#[test]
fn an_older_core_does_not_list_decks_build_and_refuses_it() {
    use aval_desktop_protocol::types::DecksBuild;
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-decks-build-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert!(!conn.hello().methods.iter().any(|m| m == "decks.build"));
    let ClientError::Core(e) = conn
        .call(&DecksBuild {
            cwd: "/work/repo".into(),
            name: "a".into(),
        })
        .unwrap_err()
    else {
        panic!("expected a core error");
    };
    assert_eq!((e.code, e.data), (ErrorCode::BadRequest, None));
}

#[test]
fn history_search_decodes_a_page_and_sends_no_empty_params() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-history")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let page = conn.call(&HistorySearch {
        query: "kanban".into(),
        cwd: Some("/work/repo".into()),
        limit: Some(2),
        before: Some("2026-12-19T00:00:00Z".into()),
    });
    assert!(page.is_ok(), "{page:?}");
    let page = page.unwrap();
    assert!(page.more);
    assert_eq!(page.rows.len(), 2);
    assert_eq!(
        (page.rows[0].cwd.as_str(), page.rows[0].here),
        ("/work/repo/crates", true)
    );
    assert!(!page.rows[1].here, "absent is false");
    let none = conn.call(&HistorySearch::default()).unwrap();
    assert!(none.rows.is_empty() && !none.more);
}
