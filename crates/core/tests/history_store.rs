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
}
