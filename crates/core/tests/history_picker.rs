mod picker {
    use aval_desktop_core::history::Record;
    use aval_desktop_core::history::picker::{Action, Button, Mode, Picker};

    fn rec(id: &str, agent: &str) -> Record {
        Record {
            id: id.into(),
            agent: agent.into(),
            title: "Titulo".into(),
            ..Record::default()
        }
    }

    #[test]
    fn enter_on_a_resumable_row_resumes_it() {
        let mut p = Picker::new();
        assert_eq!(
            p.enter(Some(&rec("a", "claude"))),
            Action::Resume("a".into())
        );
    }

    #[test]
    fn enter_on_a_row_that_cannot_resume_starts_a_new_conversation_with_the_search() {
        let mut p = Picker::new();
        p.input("pasar el blog");
        assert_eq!(
            p.enter(Some(&rec("o", "opencode"))),
            Action::NewWith("pasar el blog".into())
        );
    }

    #[test]
    fn no_result_and_no_text_starts_nothing() {
        let mut p = Picker::new();
        assert_eq!(p.enter(None), Action::None);
        p.input("kanban arrastrar");
        assert_eq!(p.enter(None), Action::NewWith("kanban arrastrar".into()));
    }

    #[test]
    fn rename_saves_on_enter_and_cancels_on_esc() {
        let mut p = Picker::new();
        p.start_rename(&rec("a", "claude"));
        p.erase();
        p.input("a");
        assert_eq!(
            p.enter(None),
            Action::Rename {
                id: "a".into(),
                title: "Titula".into()
            }
        );
        assert_eq!(p.mode, Mode::List);
        p.start_rename(&rec("a", "claude"));
        assert_eq!(p.escape(), Action::None);
        assert_eq!(
            p.mode,
            Mode::List,
            "Esc leaves the field and the picker stays"
        );
    }

    #[test]
    fn an_empty_name_is_rejected_and_the_field_stays() {
        let mut p = Picker::new();
        p.start_rename(&rec("a", "claude"));
        for _ in 0.."Titulo".len() {
            p.erase();
        }
        assert_eq!(p.enter(None), Action::None);
        assert!(matches!(p.mode, Mode::Rename { .. }));
    }

    #[test]
    fn delete_asks_first_with_the_focus_on_cancel_and_enter_or_esc_delete_nothing() {
        let mut p = Picker::new();
        p.ask_delete(&rec("a", "claude"));
        assert_eq!(
            p.mode,
            Mode::Delete {
                id: "a".into(),
                focus: Button::Cancel
            }
        );
        assert_eq!(p.enter(None), Action::None);
        assert_eq!(p.mode, Mode::List);
        p.ask_delete(&rec("a", "claude"));
        assert_eq!(p.escape(), Action::None);
        assert_eq!(p.mode, Mode::List);
    }

    #[test]
    fn delete_needs_the_focus_moved_to_the_confirm_button() {
        let mut p = Picker::new();
        p.ask_delete(&rec("a", "claude"));
        p.move_by(1, 0);
        assert_eq!(p.enter(None), Action::Delete("a".into()));
    }

    #[test]
    fn esc_in_the_list_closes_and_typing_resets_the_page_and_selection() {
        let mut p = Picker::new();
        p.move_by(3, 10);
        p.load_more();
        assert_eq!((p.selected, p.pages), (3, 2));
        p.input("x");
        assert_eq!((p.selected, p.pages), (0, 1));
        assert_eq!(p.escape(), Action::Close);
    }
}
