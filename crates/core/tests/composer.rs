mod composer {
    use aval_desktop_core::composer::*;
    use aval_desktop_core::conversation::SlashCommand;

    fn typed(text: &str) -> Composer {
        let mut c = Composer::default();
        c.insert(text);
        c
    }

    fn send(text: &str) -> Action {
        Action::Send(text.into())
    }

    #[test]
    fn empty_text_does_not_send() {
        let mut c = Composer::default();
        assert_eq!(c.enter(), Action::None);
        c.insert("  \n ");
        assert_eq!(c.enter(), Action::None);
    }

    #[test]
    fn enter_sends_and_clears_and_shift_enter_is_a_newline() {
        let mut c = typed("uno");
        c.insert("\n");
        c.insert("dos");
        assert_eq!(c.enter(), send("uno\ndos"));
        assert_eq!(c.text(), "");
    }

    #[test]
    fn while_running_messages_queue_and_go_one_per_turn_end_in_order() {
        let mut c = typed("a");
        assert_eq!(c.enter(), send("a"));
        for t in ["b", "c"] {
            c.insert(t);
            assert_eq!(c.enter(), Action::None);
        }
        assert_eq!(c.queue(), ["b", "c"]);
        assert_eq!(c.finished(), send("b"));
        assert_eq!(c.finished(), send("c"));
        assert_eq!(c.finished(), Action::None);
    }

    #[test]
    fn esc_twice_cancels_and_keeps_the_queue() {
        let mut c = typed("a");
        c.enter();
        c.insert("b");
        c.enter();
        assert_eq!(c.escape(), Action::None);
        assert!(c.armed());
        assert_eq!(c.escape(), Action::Cancel);
        assert_eq!(c.queue(), ["b"]);
        assert_eq!(c.finished(), send("b"));
    }

    #[test]
    fn typing_between_escapes_disarms() {
        let mut c = typed("a");
        c.enter();
        c.escape();
        c.insert("x");
        assert_eq!(c.escape(), Action::None);
    }

    #[test]
    fn esc_when_idle_does_nothing() {
        assert_eq!(Composer::default().escape(), Action::None);
    }

    #[test]
    fn a_queued_message_can_be_removed() {
        let mut c = typed("a");
        c.enter();
        c.insert("b");
        c.enter();
        c.unqueue(0);
        assert_eq!(c.finished(), Action::None);
    }

    #[test]
    fn permission_open_ignores_input() {
        let mut c = typed("hola");
        c.set_locked(true);
        assert_eq!(c.insert("x"), Action::None);
        c.backspace();
        assert_eq!(c.enter(), Action::None);
        assert_eq!(c.escape(), Action::None);
        assert_eq!(c.text(), "hola");
        c.set_locked(false);
        assert_eq!(c.enter(), send("hola"));
    }

    #[test]
    fn offline_keeps_the_text_and_never_sends_by_itself() {
        let mut c = typed("hola");
        c.set_offline(true);
        assert_eq!(c.enter(), Action::None);
        assert_eq!(c.text(), "hola");
        c.set_offline(false);
        assert_eq!(c.text(), "hola");
        assert_eq!(c.enter(), send("hola"));
    }

    #[test]
    fn offline_holds_the_queue_at_turn_end() {
        let mut c = typed("a");
        c.enter();
        c.insert("b");
        c.enter();
        c.set_offline(true);
        assert_eq!(c.finished(), Action::None);
        assert_eq!(c.queue(), ["b"]);
    }

    /// A card's command is not typed: the draft stays as it was, and it waits its turn.
    #[test]
    fn a_submitted_command_leaves_the_draft_alone() {
        let mut c = typed("a medias");
        assert_eq!(c.submit("/compact".into()), send("/compact"));
        assert_eq!(c.text(), "a medias");
        assert_eq!(c.submit("/compact".into()), Action::None);
        assert_eq!(c.queue(), ["/compact"]);
        c.set_offline(true);
        assert_eq!(c.submit("/other".into()), Action::None);
        assert_eq!(c.queue(), ["/compact"]);
    }

    fn with_commands(text: &str) -> Composer {
        let mut c = Composer::default();
        c.set_commands(
            ["review", "relay", "rename", "plan"]
                .map(|name| SlashCommand {
                    name: name.into(),
                    description: format!("{name} it"),
                })
                .into(),
        );
        c.insert(text);
        c
    }

    #[test]
    fn slash_at_the_start_filters_and_enter_inserts_the_choice() {
        let mut c = with_commands("/re");
        assert_eq!(c.menu(), ["review", "relay", "rename"]);
        c.select(1);
        assert_eq!(c.enter(), Action::None);
        assert_eq!(c.text(), "/relay ");
        assert!(c.menu().is_empty());
    }

    #[test]
    fn the_menu_describes_each_command() {
        let c = with_commands("/re");
        assert_eq!(c.describe("review"), "review it");
        assert_eq!(c.describe("nope"), "");
    }

    #[test]
    fn slash_not_at_the_start_or_without_commands_opens_nothing() {
        assert!(with_commands("hola /re").menu().is_empty());
        let mut c = Composer::default();
        c.insert("/re");
        assert!(c.menu().is_empty());
    }

    #[test]
    fn esc_closes_the_menu_before_anything_else() {
        let mut c = with_commands("/re");
        assert_eq!(c.escape(), Action::None);
        assert!(c.menu().is_empty());
        assert!(!c.armed());
    }

    #[test]
    fn unknown_slash_command_is_sent_as_plain_text() {
        let mut c = with_commands("/nope arg");
        assert_eq!(c.enter(), send("/nope arg"));
    }

    #[test]
    fn paste_over_100_kb_is_refused() {
        let mut c = typed("hola");
        assert_eq!(c.insert(&"x".repeat(MAX_TEXT)), Action::TooLong);
        assert_eq!(c.text(), "hola");
    }

    #[test]
    fn an_unsent_draft_comes_back_and_the_box_stops_running() {
        let mut c = typed("hola");
        assert_eq!(c.enter(), send("hola"));
        assert!(c.running());
        c.unsent("hola".into());
        assert_eq!(c.text(), "hola");
        assert!(!c.running());
        assert_eq!(c.enter(), send("hola"));
    }

    #[test]
    fn an_unsent_queued_message_goes_back_to_the_front() {
        let mut c = typed("a");
        c.enter();
        for t in ["b", "c"] {
            c.insert(t);
            c.enter();
        }
        let Action::Send(b) = c.finished() else {
            panic!("no send")
        };
        c.unsent(b);
        assert_eq!(c.queue(), ["b", "c"]);
        assert!(!c.running());
    }

    #[test]
    fn indentation_is_kept_and_only_the_tail_is_trimmed() {
        let mut c = typed("    fn main() {}\n\n  ");
        assert_eq!(c.enter(), send("    fn main() {}"));
    }

    #[test]
    fn reconnecting_with_nothing_running_sends_the_next_queued_message() {
        let mut c = typed("a");
        c.enter();
        c.insert("b");
        c.enter();
        c.set_offline(true);
        assert_eq!(c.finished(), Action::None);
        assert_eq!(c.set_offline(false), send("b"));
        assert!(c.running());
    }

    #[test]
    fn reconnecting_never_sends_the_draft_or_interrupts_a_turn() {
        let mut c = typed("draft");
        c.set_offline(true);
        assert_eq!(c.set_offline(false), Action::None);
        assert_eq!(c.text(), "draft");
        let mut c = typed("a");
        c.enter();
        c.insert("b");
        c.enter();
        c.set_offline(true);
        assert_eq!(c.set_offline(false), Action::None);
    }
}
