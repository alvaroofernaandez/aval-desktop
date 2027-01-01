mod conversation_chips {
    use aval_desktop_core::conversation::chips::{
        Changed, Changes, Count, Kind, Level, ring, tokens,
    };
    use aval_desktop_core::conversation::command::Phase;
    use aval_desktop_core::conversation::*;
    use aval_desktop_core::i18n::Locale;

    fn call(t: &mut Transcript, id: &str, parent: Option<&str>, state: StepState) {
        edit(t, id, parent, state, None);
    }

    fn edit(
        t: &mut Transcript,
        id: &str,
        parent: Option<&str>,
        state: StepState,
        diff: Option<(&str, &str, &str)>,
    ) {
        let call = ToolCall {
            id: id.into(),
            title: format!("title {id}"),
            kind: match diff {
                Some(_) => StepKind::Edit,
                None => StepKind::Other,
            },
            state,
            diff: diff.map(|(path, old, new)| Diff {
                path: path.into(),
                old: old.into(),
                new: new.into(),
            }),
            parent: parent.map(str::to_string),
            prompt: None,
            result: None,
        };
        t.apply(Update::Call(call), 0);
    }

    fn file(path: &str, added: usize, removed: usize) -> Changed {
        Changed {
            path: path.into(),
            added,
            removed,
        }
    }

    #[test]
    fn chip_hidden_when_empty() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        t.finish(StopReason::EndTurn, 1);
        assert_eq!(t.helpers_chip(), None);
        assert_eq!(t.tasks_chip(), None);
        assert!(t.changes().is_empty());
        assert!(t.processes().is_empty());
    }

    #[test]
    fn helpers_count_those_at_work_over_those_of_this_turn() {
        let mut t = Transcript::default();
        t.submit("uno".into(), 0);
        call(&mut t, "old", None, StepState::Working);
        call(&mut t, "old-1", Some("old"), StepState::Working);
        t.submit("dos".into(), 1);
        for (id, state) in [
            ("a", StepState::Working),
            ("b", StepState::Working),
            ("c", StepState::Done),
        ] {
            call(&mut t, id, None, state);
            call(&mut t, &format!("{id}-1"), Some(id), state);
        }
        t.pending = Permission::from_request(
            &serde_json::json!(1),
            &serde_json::json!({"toolCall": {"toolCallId": "b-1", "title": "x"}, "options": []}),
        );
        assert_eq!(t.helpers_chip(), Some(Count { n: 2, of: 3 }));
    }

    #[test]
    fn tasks_count_the_steps_done() {
        let mut t = Transcript::default();
        let entry = |done| PlanEntry {
            text: "x".into(),
            high: false,
            done,
        };
        t.apply(Update::Plan(vec![entry(true), entry(false)]), 0);
        assert_eq!(t.tasks_chip(), Some(Count { n: 1, of: 2 }));
    }

    #[test]
    fn changes_sum_each_file_by_owner_and_move_when_a_turn_ends() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        call(&mut t, "h", None, StepState::Working);
        let done = StepState::Done;
        edit(&mut t, "1", Some("h"), done, Some(("n.md", "", "a")));
        edit(&mut t, "2", None, done, Some(("a.rs", "a", "b\nc")));
        edit(&mut t, "3", None, done, Some(("a.rs", "x\ny", "x")));
        edit(&mut t, "4", None, done, Some(("b.rs", "", "b")));
        assert!(t.changes().is_empty(), "moved before the turn ended");
        t.finish(StopReason::EndTurn, 1);
        assert_eq!(
            t.changes(),
            [
                Changes {
                    helper: None,
                    files: vec![file("a.rs", 2, 2), file("b.rs", 1, 0)],
                },
                Changes {
                    helper: Some("title h".into()),
                    files: vec![file("n.md", 1, 0)],
                },
            ]
        );
    }

    /// The card says whose files they are, and a helper's own copy only when it is one.
    #[test]
    fn change_groups_name_the_project_and_each_helpers_copy() {
        use aval_desktop_core::conversation::changed::Repo;
        use std::path::Path;
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        let done = StepState::Done;
        for (id, parent, path) in [
            ("1", None, "/w/aval/src/a.rs"),
            ("2", None, "b.rs"),
            ("3", None, "/etc/hosts"),
            ("4", Some("h"), "/w/aval/.wt/h/docs/n.md"),
            ("5", Some("i"), "/w/aval/src/c.rs"),
            ("6", Some("j"), "/w/other/d.rs"),
        ] {
            edit(&mut t, id, parent, done, Some((path, "", "a")));
        }
        t.finish(StopReason::EndTurn, 1);
        let repo = |p: &Path| {
            let of = |root: &str, store: &str| Repo {
                root: root.into(),
                store: store.into(),
            };
            [
                of("/w/aval/.wt/h", "/w/aval/.git"),
                of("/w/aval", "/w/aval/.git"),
                of("/w/other", "/w/other/.git"),
            ]
            .into_iter()
            .find(|r| p.starts_with(&r.root))
        };
        let groups = t.change_groups(Path::new("/w/aval"), repo);
        let read: Vec<_> = groups
            .iter()
            .map(|g| {
                let rows = g.rows.iter().map(|r| (r.dir.as_str(), r.name.as_str()));
                (g.name.as_str(), g.place.as_str(), rows.collect::<Vec<_>>())
            })
            .collect();
        let here = vec![("src/", "a.rs"), ("", "b.rs"), ("/etc/", "hosts")];
        assert_eq!(
            read,
            [
                ("aval", "este proyecto", here),
                ("h", "su propia copia del proyecto", vec![("docs/", "n.md")]),
                ("i", "un ayudante", vec![("src/", "c.rs")]),
                ("j", "un ayudante", vec![("/w/other/", "d.rs")]),
            ]
        );
        assert_eq!(groups[0].rows[1].file, Path::new("/w/aval/b.rs"));
    }

    /// An edit the person did not allow changed nothing, for the chip and for the footer.
    #[test]
    fn a_failed_edit_is_not_a_change() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        let diff = Some(("a.rs", "a", "b"));
        edit(&mut t, "1", None, StepState::Failed, diff);
        t.finish(StopReason::EndTurn, 1);
        assert!(t.changes().is_empty());
        let footer = t.items().iter().find_map(|i| match i {
            Item::Footer(f) => Some(f.files),
            _ => None,
        });
        assert_eq!(footer, Some(0));
    }

    #[test]
    fn a_loaded_conversation_shows_its_past_changes() {
        let mut t = Transcript::default();
        let diff = Some(("a.rs", "a", "b"));
        edit(&mut t, "1", None, StepState::Done, diff);
        t.resumed(1);
        assert_eq!(t.changes().len(), 1);
    }

    #[test]
    fn a_process_is_what_still_runs_when_the_turn_ends_newest_first() {
        let mut t = Transcript::default();
        t.submit("uno".into(), 0);
        t.command_started("t1", "cargo build", "/w", 1);
        t.command_exited("t1", 0, 2);
        t.command_started("t2", "pnpm lint", "/w", 3);
        t.command_started("t3", "pnpm dev", "/w", 4);
        assert!(t.processes().is_empty(), "the turn still waits for them");
        t.finish(StopReason::EndTurn, 5);
        t.command_exited("t2", 2, 6);
        let seen: Vec<_> = t
            .processes()
            .iter()
            .map(|c| (c.command.as_str(), c.phase(), c.exit))
            .collect();
        assert_eq!(
            seen,
            [
                ("pnpm dev", Phase::Working, None),
                ("pnpm lint", Phase::Failed, Some(2)),
            ]
        );
    }

    fn read(t: &Transcript) -> Vec<(String, String, String)> {
        let chips = t.chip_row(None);
        chips
            .iter()
            .map(|c| (c.label(), c.text(), c.aria()))
            .collect()
    }

    fn says(label: &str, text: &str, aria: &str) -> (String, String, String) {
        (label.into(), text.into(), aria.into())
    }

    #[test]
    fn the_row_has_a_chip_from_its_first_item() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        assert_eq!(read(&t), []);
        let entry = |done| PlanEntry {
            text: "x".into(),
            high: false,
            done,
        };
        t.apply(Update::Plan(vec![entry(true), entry(false)]), 0);
        let tasks = says("Tareas", "1/2", "Tareas: 1 de 2 hechas");
        assert_eq!(read(&t), std::slice::from_ref(&tasks));

        call(&mut t, "h", None, StepState::Working);
        let diff = Some(("a.rs", "", "a"));
        edit(&mut t, "1", Some("h"), StepState::Done, diff);
        t.command_started("t1", "pnpm dev", "/w", 1);
        t.finish(StopReason::EndTurn, 2);
        let helpers = says("Ayudantes", "1/1", "Ayudantes: 1 trabajando de 1");
        let changes = says("Cambios", "1", "Cambios en esta conversación: 1 archivo");
        let title = "Procesos en segundo plano";
        let working = says("Procesos", "1", &format!("{title}: 1 trabajando"));
        let row = |p| [helpers.clone(), p, changes.clone(), tasks.clone()];
        assert_eq!(read(&t), row(working));

        t.command_exited("t1", 2, 3);
        let failed = says("Procesos", "1 falló", &format!("{title}: 1 falló"));
        assert_eq!(read(&t), row(failed));
        assert!(t.chip_row(None)[1].failed);
    }

    /// What ended well has nothing left to say.
    #[test]
    fn a_finished_process_leaves_no_chip() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        t.command_started("t1", "cargo build", "/w", 1);
        t.finish(StopReason::EndTurn, 2);
        assert_eq!(t.chip_row(None).len(), 1);
        t.command_exited("t1", 0, 3);
        assert_eq!(t.chip_row(None), []);
    }

    /// Red until the person sees it; the open card keeps its chip.
    #[test]
    fn a_failed_process_is_red_until_its_card_opens() {
        let mut t = Transcript::default();
        t.submit("hola".into(), 0);
        t.command_started("t1", "pnpm lint", "/w", 1);
        t.finish(StopReason::EndTurn, 2);
        t.command_exited("t1", 2, 3);
        assert!(t.chip_row(None)[0].failed);
        let open = t.chip_row(Some(Kind::Processes));
        let seen: Vec<_> = open.iter().map(|c| (c.failed, c.count.n)).collect();
        assert_eq!(seen, [(false, 0)]);
        t.see_failed();
        assert_eq!(t.chip_row(None), []);
        assert_eq!(t.processes().len(), 1, "the card still lists it");
    }

    #[test]
    fn a_process_row_says_its_time_and_its_exit_code() {
        let mut t = Transcript::default();
        t.command_started("t1", "pnpm lint", "/w", 1_000);
        let row = |t: &Transcript, now| match &t.items()[0] {
            Item::Command(c) => c.job(now),
            _ => unreachable!(),
        };
        let states = [
            (42_900, "Trabajando · 41 s"),
            (61_000, "Trabajando · 1 min"),
            (3_601_000, "Trabajando · 1 h"),
        ];
        for (now, state) in states {
            assert_eq!(row(&t, now).state, state);
        }
        let mut stopped = Transcript::default();
        stopped.command_started("t1", "pnpm lint", "/w", 1_000);
        stopped.command_stopped("t1", 4_000);
        assert_eq!(row(&stopped, 90_000).state, "Detenido · 3 s");

        t.command_exited("t1", 2, 9_000);
        let job = row(&t, 90_000);
        assert_eq!(job.state, "Falló · 8 s");
        assert_eq!(job.code.as_deref(), Some("código 2"));
        assert_eq!(
            job.aria(true),
            "pnpm lint, Falló · 8 s, código 2. Ver su salida"
        );
        assert_eq!(job.aria(false), "pnpm lint, Falló · 8 s, código 2");
    }

    #[test]
    fn the_ring_warns_only_with_relay_on() {
        let at = |used, relay| ring(Some((used, 200)), relay);
        assert_eq!(at(76, true), Some((38, Level::Normal)));
        assert_eq!(at(99, true), Some((49, Level::Normal)));
        assert_eq!(at(100, true), Some((50, Level::Warn)));
        assert_eq!(at(119, true), Some((59, Level::Warn)));
        assert_eq!(at(120, true), Some((60, Level::Full)));
        assert_eq!(at(180, false), Some((90, Level::Normal)));
    }

    #[test]
    fn tokens_read_in_thousands_and_millions() {
        let read = |n| tokens(Locale::EsEs, n);
        let all = [900, 76_900, 200_000, 1_000_000, 1_240_000].map(read);
        assert_eq!(all, ["900", "76k", "200k", "1M", "1,2M"]);
    }

    /// The button is there only when the agent lists the command itself.
    #[test]
    fn room_is_made_with_the_command_the_agent_lists() {
        let mut t = Transcript::default();
        let named = |name: &str| SlashCommand {
            name: name.into(),
            description: String::new(),
        };
        t.apply(Update::Commands(vec![named("compact-logs")]), 0);
        assert_eq!(t.compact(), None);
        t.apply(Update::Commands(vec![named("review"), named("compact")]), 0);
        assert_eq!(t.compact().as_deref(), Some("/compact"));
    }

    #[test]
    fn no_usage_no_ring() {
        assert_eq!(ring(None, true), None);
        assert_eq!(ring(Some((5, 0)), true), None);
    }
}
