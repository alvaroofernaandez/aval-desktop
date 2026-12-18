use aval_desktop_core::conversation::turn::{duration, stop_reason};
use aval_desktop_core::conversation::*;
use serde_json::json;

#[test]
fn the_notices_use_the_strings_of_the_boards() {
    assert_eq!(
        Notice::Stopped { secs: 42 }.text(),
        "Lo detuviste a los 42 s"
    );
    assert_eq!(
        Notice::MaxTokens.text(),
        "La respuesta llegó a su longitud máxima"
    );
    assert_eq!(Notice::MaxTokens.actions(), ["Continuar"]);
    assert_eq!(Notice::Refused.text(), "El agente rechazó esta petición");
    let rate = Notice::RateLimited { secs: 30 };
    assert_eq!(rate.text(), "Demasiadas peticiones; se reintenta en 30 s");
    assert_eq!(rate.actions(), ["Reintentar ahora"]);
    let closed = Notice::AgentClosed {
        agent: "Claude Code".into(),
    };
    assert_eq!(closed.text(), "Claude Code se ha cerrado");
    assert_eq!(closed.actions(), ["Ver detalles", "Reintentar"]);
    assert_eq!(
        Notice::Timeout.text(),
        "Tardó demasiado en responder. Reintenta o empieza una conversación nueva."
    );
}

#[test]
fn durations_read_like_the_footer() {
    assert_eq!(duration(42_000), "42 s");
    assert_eq!(duration(108_000), "1 min 48 s");
}

#[test]
fn a_stop_reason_is_read_from_the_prompt_result() {
    assert_eq!(
        stop_reason(&json!({"stopReason": "max_tokens"})),
        Some(StopReason::MaxTokens)
    );
    assert_eq!(stop_reason(&json!({"stopReason": "nope"})), None);
}
