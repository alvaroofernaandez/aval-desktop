mod picker {
    use aval_desktop_core::composer::picker::Kind;
    use aval_desktop_core::composer::{Action, Composer};

    fn modes() -> Vec<(String, String)> {
        [("default", "Preguntar antes"), ("plan", "Plan")]
            .map(|(i, n)| (i.to_string(), n.to_string()))
            .to_vec()
    }

    #[test]
    fn the_agent_picker_lists_every_agent_with_the_current_one_checked() {
        let mut c = Composer::default();
        c.open_agents("claude");
        let p = c.picker().unwrap();
        assert_eq!(p.kind, Kind::Agent);
        let groups: Vec<_> = p.rows.iter().map(|r| r.group.as_str()).collect();
        assert_eq!(
            groups,
            [
                "Anthropic · Claude Code",
                "OpenAI · Codex",
                "Google · Gemini CLI",
                "OpenCode"
            ]
        );
        let checked: Vec<_> = p.rows.iter().map(|r| r.checked).collect();
        assert_eq!(checked, [true, false, false, false]);
        assert_eq!(p.selected, 0);
        assert_eq!(p.len(), 5, "four agents and the Settings row");
    }

    #[test]
    fn enter_on_another_agent_switches_and_on_the_current_one_only_closes() {
        let mut c = Composer::default();
        c.open_agents("claude");
        assert_eq!(c.enter(), Action::None);
        assert!(c.picker().is_none());
        c.open_agents("claude");
        c.select(1);
        assert_eq!(c.enter(), Action::SwitchAgent("codex".into()));
        assert!(c.picker().is_none());
    }

    #[test]
    fn the_last_row_opens_settings_and_up_wraps_to_it() {
        let mut c = Composer::default();
        c.open_agents("claude");
        c.select(-1);
        assert_eq!(c.picker().unwrap().selected, 4);
        assert_eq!(c.enter(), Action::OpenSettings);
    }

    #[test]
    fn a_mode_row_sets_the_mode_and_the_current_one_is_checked() {
        let mut c = Composer::default();
        c.open_modes(&modes(), Some("default"));
        let p = c.picker().unwrap();
        assert_eq!(p.kind, Kind::Mode);
        assert_eq!(p.rows[0].label, "Preguntar antes");
        assert!(p.rows[0].checked && !p.rows[1].checked);
        c.select(1);
        assert_eq!(c.enter(), Action::SetMode("plan".into()));
    }

    #[test]
    fn esc_closes_the_picker_and_typing_goes_nowhere_while_it_is_open() {
        let mut c = Composer::default();
        c.open_agents("claude");
        c.insert("hola");
        assert_eq!(c.text(), "");
        assert!(c.menu_open());
        c.escape();
        assert!(c.picker().is_none());
        c.open_modes(&[], None);
        assert!(c.picker().is_none(), "no modes, no picker");
    }
}
