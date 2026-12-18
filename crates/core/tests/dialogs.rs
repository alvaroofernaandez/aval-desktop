use aval_desktop_core::dialogs::*;

fn button(id: &str, role: Role) -> Button {
    Button {
        id: id.into(),
        role,
    }
}

fn request(id: &str, destructive: bool, opener: &str) -> Request {
    Request {
        id: id.into(),
        destructive,
        fields: 0,
        buttons: vec![button("cancel", Role::Cancel), button("go", Role::Primary)],
        opener: opener.into(),
        phase: Phase::Confirm,
    }
}

fn focused(host: &Host) -> Option<Target> {
    host.focus().cloned()
}

#[test]
fn phases_advance_in_order() {
    let mut phase = Phase::Preview;
    for next in [Phase::Confirm, Phase::Run, Phase::Ok] {
        phase = phase.to(next).unwrap();
        assert_eq!(phase, next);
    }
}

#[test]
fn an_illegal_jump_is_rejected() {
    assert_eq!(
        Phase::Preview.to(Phase::Run),
        Err(IllegalJump {
            from: Phase::Preview,
            to: Phase::Run
        })
    );
    assert!(Phase::Ok.to(Phase::Confirm).is_err());
    assert!(Phase::Run.to(Phase::Confirm).is_err());
}

#[test]
fn a_run_may_fail_and_a_preview_may_be_blocked_or_rejected() {
    assert_eq!(Phase::Run.to(Phase::Fail), Ok(Phase::Fail));
    assert_eq!(Phase::Preview.to(Phase::Blocked), Ok(Phase::Blocked));
    assert_eq!(Phase::Preview.to(Phase::Rejected), Ok(Phase::Rejected));
}

#[test]
fn a_destructive_dialog_focuses_cancel_and_ignores_enter() {
    let mut host = Host::default();
    host.request(request("rm", true, "pane-1"));
    assert_eq!(focused(&host), Some(Target::Button("cancel".into())));
    assert_eq!(host.key(Key::Enter), Outcome::Ignored);
    assert!(host.is_open());
}

#[test]
fn enter_runs_a_destructive_primary_only_after_the_user_tabbed_to_it() {
    let mut host = Host::default();
    host.request(request("rm", true, "pane-1"));
    assert_eq!(host.key(Key::Tab), Outcome::Moved);
    assert_eq!(focused(&host), Some(Target::Button("go".into())));
    assert_eq!(host.key(Key::Enter), Outcome::Activate("go".into()));
}

#[test]
fn a_safe_dialog_focuses_the_primary_and_enter_runs_it() {
    let mut host = Host::default();
    host.request(request("save", false, "pane-1"));
    assert_eq!(focused(&host), Some(Target::Button("go".into())));
    assert_eq!(host.key(Key::Enter), Outcome::Activate("go".into()));
}

#[test]
fn a_field_takes_the_first_focus() {
    let mut host = Host::default();
    let mut r = request("name", false, "pane-1");
    r.fields = 1;
    host.request(r);
    assert_eq!(focused(&host), Some(Target::Field(0)));
}

#[test]
fn tab_stays_inside_in_both_directions() {
    let mut host = Host::default();
    let mut r = request("name", false, "pane-1");
    r.fields = 1;
    host.request(r);
    let mut seen = vec![focused(&host).unwrap()];
    for _ in 0..3 {
        assert_eq!(host.key(Key::Tab), Outcome::Moved);
        seen.push(focused(&host).unwrap());
    }
    assert_eq!(
        seen,
        vec![
            Target::Field(0),
            Target::Button("cancel".into()),
            Target::Button("go".into()),
            Target::Field(0),
        ]
    );
    host.key(Key::ShiftTab);
    assert_eq!(focused(&host), Some(Target::Button("go".into())));
}

#[test]
fn escape_closes_and_returns_the_opener() {
    let mut host = Host::default();
    host.request(request("rm", true, "sidebar-row"));
    assert_eq!(host.key(Key::Esc), Outcome::Close("sidebar-row".into()));
    assert!(!host.is_open());
    assert_eq!(focused(&host), None);
}

#[test]
fn a_second_request_waits_for_the_first_to_close() {
    let mut host = Host::default();
    assert!(host.request(request("a", false, "one")));
    assert!(!host.request(request("b", false, "two")));
    assert_eq!(host.current().unwrap().id, "a");
    assert_eq!(host.key(Key::Esc), Outcome::Close("one".into()));
    assert_eq!(host.current().unwrap().id, "b");
    assert_eq!(focused(&host), Some(Target::Button("go".into())));
}

#[test]
fn while_it_runs_only_the_phase_moves_it() {
    let mut host = Host::default();
    host.request(request("run", false, "one"));
    host.advance(Phase::Run).unwrap();
    assert_eq!(host.key(Key::Esc), Outcome::Ignored);
    assert_eq!(host.key(Key::Enter), Outcome::Ignored);
    assert_eq!(host.key(Key::Tab), Outcome::Ignored);
    assert!(host.advance(Phase::Confirm).is_err());
    host.advance(Phase::Ok).unwrap();
    assert_eq!(host.key(Key::Esc), Outcome::Close("one".into()));
}

#[test]
fn the_role_is_alertdialog_only_if_destructive() {
    let mut host = Host::default();
    host.request(request("rm", true, "x"));
    assert_eq!(host.current().unwrap().aria_role(), "alertdialog");
    host.key(Key::Esc);
    host.request(request("save", false, "x"));
    assert_eq!(host.current().unwrap().aria_role(), "dialog");
}

mod ask {
    use aval_desktop_core::decisions::{Choice, Face};
    use aval_desktop_core::dialogs::ask::{
        AcpReply, Ask, Outcome, PermKind, PermOption, Press, Reply,
    };
    use serde_json::{Value, json};

    fn form(rev: u64, fields: Value) -> Ask {
        let payload = json!({"title": "¿Dónde guardo el deck?", "fields": fields});
        Ask::shown("u2", rev, "form", &payload, "claude · api", 0)
    }

    fn sent(press: Option<Press>) -> Value {
        match press {
            Some(Press::Send(Reply::Ui { answer, .. })) => answer,
            other => panic!("no ui answer: {other:?}"),
        }
    }

    fn fields() -> Value {
        json!([
            {"name": "path", "label": "Carpeta", "type": "text"},
            {"name": "commit", "type": "bool"},
            {"name": "env", "type": "choice", "options": ["dev", "prod"]}
        ])
    }

    fn permission() -> Ask {
        let options = vec![
            PermOption {
                id: "a1".into(),
                kind: PermKind::AllowOnce,
            },
            PermOption {
                id: "a2".into(),
                kind: PermKind::AllowAlways,
            },
            PermOption {
                id: "r1".into(),
                kind: PermKind::RejectOnce,
            },
        ];
        Ask::permission(
            "Claude Code",
            "Claude Code quiere ejecutar los tests",
            Some("para comprobar las esperas"),
            Some("cargo test -p protocol"),
            options,
            0,
        )
    }

    #[test]
    fn secret_answer_has_no_value() {
        let payload = json!({"name": "STRIPE_SECRET_KEY", "env": "dev", "value": "sk_test_leak"});
        let mut ask = Ask::shown("u1", 1, "secret", &payload, "codex · web", 0);
        let reply = ask.secret_done(true).unwrap();
        let answer = json!({"name": "STRIPE_SECRET_KEY", "saved": true});
        assert_eq!(
            reply,
            Reply::Ui {
                id: "u1".into(),
                rev: 1,
                answer
            }
        );
        assert!(!format!("{ask:?}").contains("sk_test_leak"));
    }

    #[test]
    fn a_form_answers_an_object_keyed_by_field_name() {
        let mut ask = form(1, fields());
        ask.set_text("path", "docs/decks");
        ask.toggle("commit");
        ask.pick("env", 1);
        let answer = sent(ask.press(Choice::Once));
        assert_eq!(
            answer,
            json!({"path": "docs/decks", "commit": true, "env": "prod"})
        );
    }

    #[test]
    fn a_stale_form_asks_again_and_keeps_what_was_typed() {
        let mut ask = form(1, fields());
        ask.set_text("path", "docs/decks");
        ask.toggle("commit");
        let again = json!([
            {"name": "path", "type": "text"},
            {"name": "commit", "type": "choice", "options": ["sí", "no"]}
        ]);
        ask.shown_again(2, &json!({"title": "Otra", "fields": again}));
        let card = ask.card_view(0, false);
        assert_eq!(card.face, Face::Pending);
        assert_eq!(
            card.line.as_deref(),
            Some("Ha cambiado la pregunta; responde otra vez")
        );
        assert_eq!(ask.rev(), 2);
        // `commit` changed type, so its value is not kept.
        assert_eq!(
            sent(ask.press(Choice::Once)),
            json!({"path": "docs/decks", "commit": null})
        );
    }

    #[test]
    fn a_stale_answer_from_core_asks_again() {
        let mut ask = form(1, fields());
        ask.set_text("path", "x");
        sent(ask.press(Choice::Once));
        ask.outcome(Outcome::Stale);
        let card = ask.card_view(0, false);
        assert_eq!(card.face, Face::Pending);
        assert_eq!(
            card.line.as_deref(),
            Some("Ha cambiado la pregunta; responde otra vez")
        );
        assert_eq!(sent(ask.press(Choice::Once))["path"], json!("x"));
    }

    #[test]
    fn answered_elsewhere_is_a_receipt_not_an_error() {
        for outcome in [Outcome::Done, Outcome::Taken] {
            let mut ask = form(1, fields());
            sent(ask.press(Choice::Once));
            ask.outcome(outcome);
            let card = ask.card_view(0, false);
            assert_eq!(card.face, Face::Receipt { ok: true }, "{outcome:?}");
            assert_eq!(card.line.as_deref(), Some("Respuesta enviada"));
            assert!(ask.press(Choice::Once).is_none(), "one answer per revision");
        }
    }

    #[test]
    fn offline_keeps_the_card_and_says_it_reconnects() {
        let mut ask = form(1, fields());
        sent(ask.press(Choice::Once));
        ask.outcome(Outcome::Offline);
        let card = ask.card_view(0, true);
        assert_eq!(card.face, Face::Pending);
        assert_eq!(card.status.as_deref(), Some("Reconectando con aval"));
        assert!(card.buttons.iter().all(|b| !b.enabled));
        ask.outcome(Outcome::Gone);
        assert!(!ask.shown_now());
    }

    #[test]
    fn a_permission_answers_the_matching_option_and_cancelled_on_esc() {
        for (choice, id, line) in [
            (Choice::Once, "a1", "Permitido"),
            (Choice::Always, "a2", "Permitido siempre en esta carpeta"),
            (Choice::Deny, "r1", "No permitido"),
        ] {
            let mut ask = permission();
            let press = ask.press(choice);
            assert_eq!(
                press,
                Some(Press::Send(Reply::Acp(AcpReply::Selected(id.into()))))
            );
            ask.outcome(Outcome::Done);
            assert_eq!(ask.card_view(0, false).line.as_deref(), Some(line));
        }
        let mut ask = permission();
        assert_eq!(
            ask.escape(),
            Some(Press::Send(Reply::Acp(AcpReply::Cancelled)))
        );
    }

    #[test]
    fn a_permission_card_starts_on_no_permitir() {
        let card = permission().card_view(0, false);
        let labels: Vec<_> = card.buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "No permitir",
                "Permitir siempre en esta carpeta",
                "Permitir"
            ]
        );
        assert_eq!(card.focus, Some(Choice::Deny));
        assert_eq!(card.headline, "Claude Code quiere ejecutar los tests");
        assert_eq!(
            card.why.as_deref(),
            Some("Por qué: para comprobar las esperas")
        );
        assert_eq!(card.tool_label.as_deref(), Some("Lo que hará"));
    }

    #[test]
    fn an_unknown_kind_never_approves() {
        let payload = json!({"title": "claude · api quiere borrar datos de Docker sin usar"});
        let mut ask = Ask::shown("u3", 1, "guard_ask", &payload, "claude · api", 0);
        let card = ask.card_view(0, false);
        let labels: Vec<_> = card.buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["No permitir", "Ver detalles"]);
        assert_eq!(card.focus, Some(Choice::Deny));
        assert!(card.buttons.iter().all(|b| b.choice != Choice::Once));
        assert_eq!(ask.press(Choice::Always), Some(Press::Details));
        assert!(ask.card_view(0, false).tool.is_some());
        assert_eq!(ask.press(Choice::Once), None);
        assert_eq!(ask.escape(), Some(Press::Dismiss));
        let card = ask.card_view(0, false);
        assert_eq!(card.face, Face::Receipt { ok: false });
        assert_eq!(card.line.as_deref(), Some("No permitido"));
    }

    #[test]
    fn a_secret_card_saves_in_the_terminal_and_never_holds_a_value() {
        let payload = json!({"name": "SESSION_SECRET", "env": "dev", "why": "Para firmar las cookies.", "gen": true});
        let mut ask = Ask::shown("u4", 1, "secret", &payload, "claude · api", 0);
        let card = ask.card_view(0, false);
        assert_eq!(card.headline, "¿Guardar SESSION_SECRET para dev?");
        assert_eq!(
            card.note.as_deref(),
            Some("Se guarda en el Llavero de macOS. El agente nunca ve el valor.")
        );
        let labels: Vec<_> = card.buttons.iter().map(|b| b.label.as_str()).collect();
        assert_eq!(labels, ["Ahora no", "Generar 32 caracteres", "Guardar"]);
        assert_eq!(ask.press(Choice::Once), Some(Press::SaveSecret));
        assert_eq!(ask.press(Choice::Always), Some(Press::GenerateSecret));
        ask.secret_done(true);
        ask.outcome(Outcome::Done);
        let card = ask.card_view(0, false);
        assert_eq!(card.line.as_deref(), Some("SESSION_SECRET guardado"));
        assert_eq!(card.tool.as_deref(), Some("dev · el valor no se muestra"));
        let mut later = Ask::shown("u5", 1, "secret", &payload, "claude · api", 0);
        assert_eq!(
            sent(later.press(Choice::Deny)),
            json!({"name": "SESSION_SECRET", "saved": false})
        );
    }

    #[test]
    fn a_secret_runs_the_aval_cli_with_its_name_and_echo_off() {
        let payload = json!({"name": "SESSION_SECRET", "gen": true});
        let ask = Ask::shown("u4", 1, "secret", &payload, "claude · api", 0);
        let set = ask.secret_command(Press::SaveSecret).unwrap();
        assert_eq!(set[..2], ["sh", "-c"]);
        assert!(set[2].starts_with("stty -echo; exec aval secrets set "));
        assert_eq!(set[3..], ["sh", "SESSION_SECRET"]);
        assert_eq!(
            ask.secret_command(Press::GenerateSecret).unwrap(),
            ["aval", "secrets", "gen", "SESSION_SECRET", "--length", "32"]
        );
        assert_eq!(ask.secret_command(Press::Dismiss), None);
        assert_eq!(form(1, fields()).secret_command(Press::SaveSecret), None);
    }

    #[test]
    fn the_log_line_has_the_kind_and_outcome_only() {
        let mut ask = form(1, fields());
        ask.set_text("path", "notas/privadas");
        sent(ask.press(Choice::Once));
        ask.outcome(Outcome::Done);
        assert_eq!(ask.log_line(), "ask kind=form outcome=sent");
        let mut ask = permission();
        ask.escape();
        assert_eq!(ask.log_line(), "ask kind=permission outcome=cancelled");
        let mut ask = Ask::shown("u3", 1, "guard_ask", &json!({}), "x", 0);
        ask.escape();
        assert_eq!(ask.log_line(), "ask kind=unknown outcome=deny");
    }
}
