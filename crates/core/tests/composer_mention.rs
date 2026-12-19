mod mention {
    use aval_desktop_core::composer::Composer;
    use aval_desktop_core::composer::mention::{fuzzy, linked, query};

    fn files() -> Vec<String> {
        [
            "README.md",
            "src/main.rs",
            "src/app/mod.rs",
            "docs/maintenance.md",
        ]
        .map(String::from)
        .to_vec()
    }

    #[test]
    fn the_query_is_the_last_word_when_it_starts_with_at() {
        assert_eq!(query("mira @src/ma"), Some("src/ma"));
        assert_eq!(query("@"), Some(""));
        assert_eq!(query("mira @src/ma "), None);
        assert_eq!(query("a@b.com"), None);
        assert_eq!(query("sin arroba"), None);
    }

    #[test]
    fn fuzzy_matches_subsequences_and_prefers_the_file_name() {
        let f = files();
        assert_eq!(fuzzy("mrs", &f, 8), ["src/main.rs", "src/app/mod.rs"]);
        assert_eq!(fuzzy("main", &f, 8), ["src/main.rs", "docs/maintenance.md"]);
        assert_eq!(fuzzy("MAIN", &f, 1), ["src/main.rs"]);
        assert!(fuzzy("zzz", &f, 8).is_empty());
    }

    #[test]
    fn an_empty_query_lists_the_paths_as_given_up_to_the_limit() {
        assert_eq!(fuzzy("", &files(), 2), ["README.md", "src/main.rs"]);
    }

    #[test]
    fn linked_returns_the_listed_paths_the_text_mentions() {
        let f = files();
        let text = "mira @src/main.rs y @README.md, @nada.rs, @src/main.rs otra vez";
        assert_eq!(linked(text, &f), ["src/main.rs", "README.md"]);
        assert!(linked("a@src/main.rs", &f).is_empty());
    }

    #[test]
    fn enter_on_the_mention_menu_writes_the_path_and_does_not_send() {
        let mut c = Composer::default();
        c.set_files(files());
        c.insert("mira @mrs");
        assert_eq!(c.mention_menu(), ["src/main.rs", "src/app/mod.rs"]);
        c.select(1);
        assert_eq!(c.enter(), aval_desktop_core::composer::Action::None);
        assert_eq!(c.text(), "mira @src/app/mod.rs ");
        assert!(c.mention_menu().is_empty());
    }

    #[test]
    fn esc_closes_the_mention_menu_and_no_files_means_no_menu() {
        let mut c = Composer::default();
        c.insert("@");
        assert!(c.mention_menu().is_empty());
        c.set_files(files());
        assert_eq!(c.mention_menu().len(), 4);
        c.escape();
        assert!(c.mention_menu().is_empty());
        assert_eq!(c.text(), "@");
    }
}
