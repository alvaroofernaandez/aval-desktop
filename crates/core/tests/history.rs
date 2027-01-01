mod history {
    use aval_desktop_core::history::{
        PAGE, Record, can_resume, list, live, project_name, turns_label, when_label,
    };

    fn rec(id: &str, project: &str, title: &str, prompt: &str, last: i64) -> Record {
        Record {
            id: id.into(),
            agent: "claude".into(),
            project: project.into(),
            title: title.into(),
            answer: format!("answer of {id}"),
            prompt: prompt.into(),
            turns: Some(3),
            last,
            ..Record::default()
        }
    }

    fn ids(records: &[Record], hits: &[aval_desktop_core::history::Hit]) -> Vec<String> {
        hits.iter().map(|h| records[h.index].id.clone()).collect()
    }

    #[test]
    fn search_ranks_fuzzy_matches() {
        let records = [
            rec("none", "/w", "other", "revisar la clave guardada", 4),
            rec("inside", "/w", "other", "terror en la cola", 3),
            rec("typo", "/w", "other", "el eror de acceso vuelve", 2),
            rec("exact", "/w", "other", "el error de acceso vuelve", 1),
        ];
        let l = list(&records, "error", "/w", 1);
        assert_eq!(ids(&records, &l.here), ["exact", "inside", "typo"]);
        let l = list(&records, "eror acces", "/w", 1);
        assert_eq!(ids(&records, &l.here), ["typo", "exact"]);
    }

    #[test]
    fn a_row_core_matched_stays_below_the_rows_that_match_here() {
        // Core searches every message; the record only holds the first one.
        let deep = Record {
            matched: true,
            ..rec("deep", "/w", "other", "arregla el login", 9)
        };
        let records = [deep, rec("near", "/w", "kanban", "kanban", 1)];
        let l = list(&records, "kanban", "/w", 1);
        assert_eq!(ids(&records, &l.here), ["near", "deep"]);
    }

    #[test]
    fn a_session_of_a_subfolder_belongs_to_this_workspace() {
        let sub = Record {
            here: true,
            ..rec("sub", "/w/crates/core", "t", "p", 1)
        };
        let records = [rec("o", "/other", "t", "p", 9), sub];
        let l = list(&records, "", "/w", 1);
        assert_eq!(ids(&records, &l.here), ["sub"]);
        assert_eq!(ids(&records, &l.other), ["o"]);
        // It also fills page one before the other projects.
        assert_eq!(l.order()[0].index, 1);
    }

    #[test]
    fn a_total_core_has_not_told_is_a_floor() {
        let records: Vec<_> = (0..200)
            .map(|i| rec(&i.to_string(), "/w", "t", "kanban", i))
            .collect();
        let mut l = list(&records, "", "/w", 4);
        assert!(!l.more());
        l.unread = true;
        assert_eq!((l.count_label().as_str(), l.more()), ("200 de 200+", true));
        // A search has no older page: core answers its best rows only.
        let mut l = list(&records, "kanban", "/w", 4);
        l.unread = true;
        assert_eq!(
            (l.count_label().as_str(), l.more()),
            ("200+ resultados", false)
        );
    }

    #[test]
    fn every_word_of_the_query_must_match() {
        let records = [rec("a", "/w", "kanban", "mover tarjetas del kanban", 1)];
        assert!(list(&records, "kanban arrastrar", "/w", 1).here.is_empty());
    }

    #[test]
    fn search_shows_the_matched_words_after_tu() {
        let records = [rec("a", "/w", "t", "el error de acceso", 1)];
        let l = list(&records, "eror acces", "/w", 1);
        let parts = &l.here[0].parts;
        let hits: Vec<_> = parts
            .iter()
            .filter(|p| p.hit)
            .map(|p| p.text.as_str())
            .collect();
        assert_eq!(hits, ["error", "acceso"]);
        assert_eq!(parts[0].text, "tú: el ");
    }

    #[test]
    fn without_a_query_the_row_shows_the_answer() {
        let records = [rec("a", "/w", "t", "p", 1)];
        assert_eq!(
            list(&records, "", "/w", 1).here[0].parts[0].text,
            "answer of a"
        );
    }

    #[test]
    fn this_workspace_comes_first_then_other_projects_newest_first() {
        let records = [
            rec("o1", "/other", "t", "p", 9),
            rec("h1", "/w", "t", "p", 1),
            rec("h2", "/w", "t", "p", 5),
            rec("o2", "/other", "t", "p", 7),
        ];
        let l = list(&records, "", "/w", 1);
        assert_eq!(ids(&records, &l.here), ["h2", "h1"]);
        assert_eq!(ids(&records, &l.other), ["o1", "o2"]);
    }

    #[test]
    fn paging_loads_fifty_at_a_time() {
        let records: Vec<_> = (0..214)
            .map(|i| rec(&i.to_string(), "/w", "t", "p", i))
            .collect();
        let l = list(&records, "", "/w", 1);
        assert_eq!((l.shown, l.total, l.more()), (PAGE, 214, true));
        assert_eq!(l.count_label(), "50 de 214");
        let l = list(&records, "", "/w", 5);
        assert_eq!((l.shown, l.more()), (214, false));
    }

    #[test]
    fn page_one_without_a_search_fills_with_this_workspace_before_other_projects() {
        // The other projects are the newest, yet page one is this workspace's.
        let records: Vec<_> = (0..65)
            .map(|i| {
                rec(
                    &i.to_string(),
                    if i < 60 { "/w" } else { "/o" },
                    "t",
                    "p",
                    i,
                )
            })
            .collect();
        let l = list(&records, "", "/w", 1);
        assert_eq!((l.here.len(), l.other.len()), (50, 0));
        let l = list(&records, "", "/w", 2);
        assert_eq!((l.here.len(), l.other.len()), (60, 5));
    }

    #[test]
    fn a_search_counts_results() {
        let records = [
            rec("a", "/w", "t", "kanban", 1),
            rec("b", "/w", "t", "kanban", 2),
            rec("c", "/w", "t", "kanban", 3),
        ];
        assert_eq!(
            list(&records, "kanban", "/w", 1).count_label(),
            "3 resultados"
        );
        assert_eq!(list(&records, "kanban", "/w", 1).total, 3);
    }

    #[test]
    fn a_tombstoned_id_is_dropped() {
        let records = vec![rec("a", "/w", "t", "p", 1), rec("b", "/w", "t", "p", 2)];
        let kept = live(records, &["a".to_string()]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, "b");
    }

    #[test]
    fn opencode_cannot_resume() {
        assert!(can_resume("claude") && can_resume("codex") && can_resume("gemini"));
        assert!(!can_resume("opencode"));
    }

    #[test]
    fn time_labels_follow_the_board() {
        let now = 1_765_000_000; // 2025-12-06 05:46:40 UTC
        assert_eq!(when_label(now - 12 * 60, now, 0), "hace 12 min");
        assert_eq!(when_label(now - 2 * 3600, now, 0), "hace 2 h");
        assert_eq!(when_label(now - 40_000, now, 0), "ayer, 18:40");
        assert_eq!(when_label(now - 86_400 * 3, now, 0), "3 dic");
    }

    #[test]
    fn turns_and_project_names() {
        assert_eq!(turns_label(Some(14)), "14 turnos");
        assert_eq!(turns_label(Some(1)), "1 turno");
        assert_eq!(turns_label(None), "");
        assert_eq!(project_name("/a/b/aval-desktop/"), "aval-desktop");
    }
}
