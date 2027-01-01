mod store {
    use aval_desktop_core::history::{Record, Store};

    fn rec(id: &str, title: &str) -> Record {
        Record {
            id: id.into(),
            title: title.into(),
            project: "/w".into(),
            ..Record::default()
        }
    }

    #[test]
    fn a_deleted_id_does_not_come_back_from_the_reader() {
        let mut s = Store::default();
        s.upsert(rec("a", "mine"));
        s.delete("a");
        s.delete("a");
        assert!(s.records.is_empty());
        assert_eq!(s.deleted, ["a"], "one tombstone, however many deletes");
        s.upsert(rec("a", "again"));
        assert!(s.records.is_empty());
        let ids: Vec<_> = s
            .merged(vec![rec("a", "x"), rec("b", "y")])
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(ids, ["b"]);
    }

    #[test]
    fn rename_keeps_a_title_and_rejects_an_empty_one() {
        let mut s = Store::default();
        let found = rec("c", "from claude");
        assert!(!s.rename(&found, "   "));
        assert!(s.records.is_empty());
        assert!(s.rename(&found, "  Nuevo  "));
        assert_eq!(s.records[0].title, "Nuevo");
        assert_eq!(
            s.merged(vec![found])[0].title,
            "Nuevo",
            "our title wins over the reader's"
        );
    }

    #[test]
    fn our_record_takes_what_core_just_said_of_it() {
        let found = |last, matched| Record {
            last,
            matched,
            here: true,
            ..rec("c", "from claude")
        };
        let mut s = Store::default();
        s.rename(&found(5, true), "Nuevo");
        let of = |all: Vec<Record>| (all[0].title.clone(), all[0].last, all[0].matched);
        // It went on since the rename, and the search on screen matches it.
        let all = s.merged(vec![found(9, true)]);
        assert!(all[0].here);
        assert_eq!(of(all), ("Nuevo".into(), 9, true));
        // The match belongs to the search it was renamed in, not to the next one.
        assert_eq!(of(s.merged(Vec::new())), ("Nuevo".into(), 5, false));
    }

    #[test]
    fn the_file_round_trips_and_an_invalid_one_is_reported() {
        let mut s = Store::default();
        s.upsert(rec("a", "t"));
        s.delete("z");
        let back = Store::from_json(Some(&s.to_json()));
        assert_eq!(back.store, s);
        assert!(Store::from_json(None).invalid.is_none());
        assert!(Store::from_json(Some("{ nope")).invalid.is_some());
        let tolerant =
            Store::from_json(Some(r#"{"records":[{"id":"a","new_key":1}],"extra":true}"#));
        assert_eq!(
            tolerant.store.records[0].id, "a",
            "unknown keys are ignored"
        );
    }

    #[test]
    fn a_record_sums_up_the_transcript() {
        use aval_desktop_core::conversation::Item;
        let of = |items: &[Item]| Record::of("s1", "codex", "/w", items, 7);
        assert_eq!(of(&[]), None, "nothing was said");
        let items = [
            Item::User("\n  Arregla el login\ny los tests".into()),
            Item::Answer("\nHecho.\nCambié dos ficheros.".into()),
            Item::User("gracias".into()),
            Item::Answer("De nada.".into()),
        ];
        assert_eq!(
            of(&items),
            Some(Record {
                id: "s1".into(),
                agent: "codex".into(),
                project: "/w".into(),
                title: "Arregla el login".into(),
                answer: "Hecho.".into(),
                prompt: "\n  Arregla el login\ny los tests".into(),
                turns: Some(2),
                last: 7,
                ..Record::default()
            })
        );
        assert_eq!(of(&items[..1]).unwrap().answer, "", "not answered yet");
    }

    #[test]
    fn noting_keeps_a_chosen_title_and_never_brings_back_a_deleted_one() {
        let titles = |s: &Store| {
            s.records
                .iter()
                .map(|r| r.title.clone())
                .collect::<Vec<_>>()
        };
        let mut s = Store::default();
        s.note(rec("a", "first message"), None);
        assert_eq!(titles(&s), ["first message"]);
        s.rename(&rec("a", ""), "Mi nombre");
        let moved = Record {
            last: 9,
            ..rec("a", "first message")
        };
        s.note(moved, None);
        assert_eq!(
            (titles(&s), s.records[0].last),
            (vec!["Mi nombre".into()], 9)
        );
        // A past one that core found keeps the title the picker showed.
        s.note(rec("b", "replayed"), Some(&rec("b", "from core")));
        assert_eq!(titles(&s), ["Mi nombre", "from core"]);
        s.delete("a");
        s.note(rec("a", "again"), None);
        assert_eq!(titles(&s), ["from core"]);
    }
}
