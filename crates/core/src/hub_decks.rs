//! The Decks page of the hub (#12): the plans of the repository joined to their decks, the
//! chip each one gets and the `aval deck` arguments of its writes. Pure.

/// What `plan.ls` says of a plan's deck: the plan modified after the spec is `Stale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanDeck {
    None,
    Ok,
    Stale,
}

/// One entry of `plan.ls`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// `odd/tasks/x.md`.
    pub file: String,
    pub deck: PlanDeck,
}

/// One entry of `decks.ls`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deck {
    /// The stem of `<name>.deck.json`.
    pub name: String,
    pub spec: String,
    /// None until built.
    pub pdf: Option<String>,
    /// The spec is newer than its PDF.
    pub stale: bool,
    /// RFC 3339 modification time of the PDF.
    pub built: Option<String>,
}

/// The chip of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    /// desfasado: the PDF is older than the plan or the spec.
    Stale,
    /// al día
    Fresh,
    /// sin deck: no PDF.
    Missing,
}

/// A plan with the deck that shares its file stem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub file: String,
    pub stem: String,
    pub chip: Chip,
    pub deck: Option<Deck>,
}

/// One row per plan, in the order of `plans`; a deck without a plan is not listed.
pub fn join(plans: Vec<Plan>, decks: Vec<Deck>) -> Vec<Row> {
    plans
        .into_iter()
        .map(|plan| {
            let stem = stem(&plan.file);
            let deck = decks.iter().find(|d| d.name == stem).cloned();
            // Either side saying the PDF is behind makes it so.
            let chip = match &deck {
                Some(d) if d.pdf.is_some() && (d.stale || plan.deck == PlanDeck::Stale) => {
                    Chip::Stale
                }
                Some(d) if d.pdf.is_some() => Chip::Fresh,
                _ => Chip::Missing,
            };
            Row {
                file: plan.file,
                stem,
                chip,
                deck,
            }
        })
        .collect()
}

/// `odd/tasks/x.md` -> `x`.
fn stem(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.strip_suffix(".md").unwrap_or(name).to_string()
}

fn own(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// `aval deck check SPEC`.
pub fn check_args(spec: &str) -> Vec<String> {
    own(&["deck", "check", spec])
}

/// `aval deck build SPEC -o PDF --plan FILE`; the PDF stays where it is, else beside the spec.
pub fn build_args(spec: &str, pdf: Option<&str>, plan: &str) -> Vec<String> {
    let beside = format!("{}.pdf", spec.strip_suffix(".deck.json").unwrap_or(spec));
    let pdf = pdf.unwrap_or(&beside);
    own(&["deck", "build", spec, "-o", pdf, "--plan", plan])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(file: &str, deck: PlanDeck) -> Plan {
        Plan {
            file: file.into(),
            deck,
        }
    }

    fn deck(name: &str, pdf: bool, stale: bool) -> Deck {
        Deck {
            name: name.into(),
            spec: format!("/r/docs/decks/{name}.deck.json"),
            pdf: pdf.then(|| format!("/r/docs/decks/{name}.pdf")),
            stale,
            built: pdf.then(|| "2026-12-18T10:00:00Z".into()),
        }
    }

    fn chips(plans: Vec<Plan>, decks: Vec<Deck>) -> Vec<Chip> {
        join(plans, decks).iter().map(|r| r.chip).collect()
    }

    #[test]
    fn stale_deck_gets_the_desfasado_chip() {
        // The plan changed after the deck, though the PDF is newer than its spec.
        let by_plan = chips(
            vec![plan("odd/tasks/a.md", PlanDeck::Stale)],
            vec![deck("a", true, false)],
        );
        assert_eq!(by_plan, [Chip::Stale]);
        // The spec changed after the PDF.
        let by_spec = chips(
            vec![plan("odd/tasks/a.md", PlanDeck::Ok)],
            vec![deck("a", true, true)],
        );
        assert_eq!(by_spec, [Chip::Stale]);
        let fresh = chips(
            vec![plan("odd/tasks/a.md", PlanDeck::Ok)],
            vec![deck("a", true, false)],
        );
        assert_eq!(fresh, [Chip::Fresh]);
    }

    #[test]
    fn a_plan_without_a_pdf_is_sin_deck_and_a_deck_without_a_plan_is_not_listed() {
        let rows = join(
            vec![
                plan("odd/tasks/a.md", PlanDeck::None),
                plan("odd/tasks/b.md", PlanDeck::Stale),
                plan("odd/tasks/c.md", PlanDeck::None),
            ],
            vec![deck("b", false, true), deck("orphan", true, false)],
        );
        let seen: Vec<_> = rows
            .iter()
            .map(|r| (r.stem.as_str(), r.chip, r.deck.is_some()))
            .collect();
        assert_eq!(
            seen,
            [
                ("a", Chip::Missing, false),
                ("b", Chip::Missing, true),
                ("c", Chip::Missing, false)
            ]
        );
    }

    #[test]
    fn check_names_the_spec() {
        assert_eq!(
            check_args("/r/a.deck.json"),
            ["deck", "check", "/r/a.deck.json"]
        );
    }

    #[test]
    fn build_writes_to_the_pdf_it_has_else_beside_the_spec_and_records_the_plan() {
        let plan = "odd/tasks/a.md";
        assert_eq!(
            build_args("/r/d/a.deck.json", Some("/h/a.pdf"), plan),
            [
                "deck",
                "build",
                "/r/d/a.deck.json",
                "-o",
                "/h/a.pdf",
                "--plan",
                plan
            ]
        );
        assert_eq!(
            build_args("/r/d/a.deck.json", None, plan),
            [
                "deck",
                "build",
                "/r/d/a.deck.json",
                "-o",
                "/r/d/a.pdf",
                "--plan",
                plan
            ]
        );
    }
}
