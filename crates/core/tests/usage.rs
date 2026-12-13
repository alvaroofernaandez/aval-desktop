use aval_desktop_core::i18n::t;
use aval_desktop_core::usage::*;

fn provider(name: &str, share: Option<f64>, source: LimitSource) -> Provider {
    Provider {
        name: name.into(),
        spend_usd: Some(0.42),
        tokens: 12_900_000,
        share_percent: share,
        source,
    }
}

fn snapshot() -> Snapshot {
    Snapshot {
        providers: vec![
            provider("claude", Some(62.0), LimitSource::StatusLine),
            provider("codex", Some(18.0), LimitSource::SessionFile),
            Provider {
                spend_usd: None,
                ..provider("gemini", None, LimitSource::None)
            },
        ],
        block: Some(Block {
            active: true,
            remaining_seconds: 17_371,
            share_percent: Some(40.0),
        }),
        days: vec![
            Day {
                day: "2026-12-07".into(),
                tokens: 1_218_127_625,
                cost_usd: Some(1.5),
            },
            Day {
                day: "2026-12-08".into(),
                tokens: 900,
                cost_usd: Some(0.42),
            },
        ],
    }
}

#[test]
fn null_share_percent_is_not_available() {
    let view = view(Billing::Subscription, &snapshot(), "2026-12-08");
    assert_eq!(view.providers.len(), 3);
    assert_eq!(view.providers[2].limit, "No disponible");
    assert_eq!(view.providers[0].limit, "62 %");
}

#[test]
fn subscription_view_has_no_amounts() {
    let v = view(Billing::Subscription, &snapshot(), "2026-12-08");
    assert!(v.per_day.is_empty());
    let mut texts = vec![v.today.clone(), v.week.clone()];
    texts.extend(v.providers.iter().map(|p| p.used.clone()));
    assert!(!texts.is_empty());
    assert!(texts.iter().all(|s| !s.contains('$')), "{texts:?}");
    assert_eq!(v.providers[0].used, "12,9 M");
    assert_eq!(v.today, "900");
}

#[test]
fn api_view_has_amounts_and_per_day() {
    let v = view(Billing::Api, &snapshot(), "2026-12-08");
    assert_eq!(v.providers[0].used, "0,42 $");
    assert_eq!(v.today, "0,42 $");
    assert_eq!(v.week, "0,84 $");
    assert_eq!(
        v.providers[2].used, "No disponible",
        "null spend is not zero"
    );
    let mut unpriced = snapshot();
    unpriced.days[1].cost_usd = None;
    let v2 = view(Billing::Api, &unpriced, "2026-12-08");
    assert_eq!(v2.today, "0,00 $");
    assert_eq!(v.per_day[1], ("8 dic".to_string(), "0,42 $".to_string()));
}

#[test]
fn limit_source_wording() {
    let v = view(Billing::Subscription, &snapshot(), "2026-12-08");
    assert_eq!(v.providers[0].source, "Según Claude Code");
    assert_eq!(v.providers[1].source, "Según los archivos de Codex");
    assert_eq!(v.providers[2].source, "Gemini CLI no publica su límite.");
}

#[test]
fn block_line_and_empty() {
    let v = view(Billing::Subscription, &snapshot(), "2026-12-08");
    assert_eq!(
        v.block.as_deref(),
        Some("Ventana de 5 horas: 40 % · quedan 4 h 49 min")
    );
    let empty = view(Billing::Subscription, &Snapshot::default(), "2026-12-08");
    assert!(empty.empty);
    assert_eq!(t("usage.empty"), "Sin uso en los últimos 7 días");
}

#[test]
fn refresh_not_before_30s() {
    let mut r = Refresh::default();
    assert!(r.poll_due(1_000), "first poll on open");
    r.started(1_000);
    assert!(!r.poll_due(30_999));
    assert!(r.poll_due(31_000));
}
