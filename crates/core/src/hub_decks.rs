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
    /// Slides of its deck, when `plan.ls` counted them.
    pub slides: Option<u32>,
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
    pub slides: Option<u32>,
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
                slides: plan.slides,
                deck,
            }
        })
        .collect()
}

/// How a deck item is toned; the board colours the card edge or bullet with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Muted,
    Plain,
}

impl Tone {
    pub fn parse(tone: Option<&str>) -> Tone {
        match tone {
            Some("good") => Tone::Good,
            Some("warn") => Tone::Warn,
            Some("muted") => Tone::Muted,
            _ => Tone::Plain,
        }
    }
}

/// One card, step or row of a slide; an absent field is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlideItem {
    pub title: String,
    pub text: String,
    pub tone: Tone,
}

/// One slide as `decks.get` sends it; an absent field is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slide {
    pub layout: String,
    pub title: String,
    pub lede: String,
    pub items: Vec<SlideItem>,
}

/// What `decks.get` said of a deck.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    Slides(Vec<Slide>),
    /// The spec fails validation: core's message, to show next to a pointer to Revisar.
    Invalid(String),
}

/// One finding of `decks.check`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// 1-based; 0 is the whole deck.
    pub slide: u32,
    pub text: String,
}

/// The steps of a `decks.build`, in the order core reports them.
pub const STEPS: [&str; 5] = ["validate", "render", "layout", "print", "done"];

/// How a build ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The PDF written.
    Done(String),
    /// The spec fails validation or the layout check.
    Problems(Vec<Problem>),
    /// Core's message: no browser, already building, a socket failure.
    Failed(String),
}

/// A build of the deck `name`: how many steps core has reported and how it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub name: String,
    pub reached: usize,
    pub end: Option<End>,
}

impl Build {
    pub fn new(name: &str) -> Build {
        Build {
            name: name.to_string(),
            reached: 0,
            end: None,
        }
    }

    /// A `deck.progress` of this deck; a step this client does not know changes nothing.
    pub fn mark(&mut self, step: &str) {
        if let Some(i) = STEPS.iter().position(|s| *s == step) {
            self.reached = self.reached.max(i + 1);
        }
    }

    /// The reply: a built deck has every step, a failed one keeps the steps it reached.
    pub fn finish(&mut self, end: End) {
        if matches!(end, End::Done(_)) {
            self.reached = STEPS.len();
        }
        self.end = Some(end);
    }
}

/// How the preview draws a slide: the board's cover, statement and closing, cards, steps, and
/// a list for every other layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Cover,
    Statement,
    Closing,
    Cards,
    Steps,
    List,
}

pub fn look(layout: &str) -> Look {
    match layout {
        "cover" => Look::Cover,
        "statement" => Look::Statement,
        "closing" => Look::Closing,
        "cards" => Look::Cards,
        "steps" => Look::Steps,
        _ => Look::List,
    }
}

/// The blocks of a thumbnail: whether they sit in a row, and each one's width and height in px.
pub fn thumb_shape(layout: &str) -> (bool, &'static [(f32, f32)]) {
    match layout {
        "cover" | "closing" => (false, &[(30., 4.), (20., 2.)]),
        "statement" => (false, &[(44., 4.), (36., 4.)]),
        "cards" => (true, &[(16., 12.); 3]),
        "compare" => (true, &[(26., 14.); 2]),
        "timeline" => (true, &[(8., 14.); 5]),
        "table" => (false, &[(50., 3.); 4]),
        "checklist" => (false, &[(40., 3.); 4]),
        _ => (false, &[(44., 3.); 4]),
    }
}

/// The program that opens a PDF in the system viewer (D11), for `std::env::consts::OS`.
pub fn viewer(os: &str) -> &'static str {
    match os {
        "macos" => "open",
        _ => "xdg-open",
    }
}

/// `path` without the folder it sits in, as the board writes it (`docs/decks/a.pdf`).
pub fn relative<'a>(path: &'a str, root: &str) -> &'a str {
    path.strip_prefix(root)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(path)
}

/// The slide types `aval deck` knows, in the order the board lists them.
pub const LAYOUTS: [&str; 13] = [
    "cover",
    "section",
    "statement",
    "cards",
    "steps",
    "timeline",
    "checklist",
    "table",
    "flow",
    "tree",
    "groups",
    "compare",
    "closing",
];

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

/// The command a job runs, as the Revisar and Crear tabs show it: `aval deck check a.deck.json`.
pub fn command_line(args: &[String]) -> String {
    format!("aval {}", args.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_shows_what_the_job_runs() {
        let args = check_args("docs/decks/a.deck.json");
        assert_eq!(
            command_line(&args),
            "aval deck check docs/decks/a.deck.json"
        );
    }

    fn plan(file: &str, deck: PlanDeck) -> Plan {
        Plan {
            file: file.into(),
            deck,
            slides: None,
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

    #[test]
    fn the_viewer_is_open_on_macos_and_xdg_open_elsewhere() {
        assert_eq!(viewer("macos"), "open");
        assert_eq!(viewer("linux"), "xdg-open");
    }

    #[test]
    fn a_path_is_shown_from_the_folder_it_sits_in() {
        assert_eq!(relative("/r/docs/decks/a.pdf", "/r"), "docs/decks/a.pdf");
        assert_eq!(relative("/x/a.pdf", "/r"), "/x/a.pdf");
        assert_eq!(relative("/rr/a.pdf", "/r"), "/rr/a.pdf");
    }

    #[test]
    fn a_slide_is_drawn_as_its_layout_says_and_every_layout_has_a_thumbnail() {
        assert_eq!(look("cover"), Look::Cover);
        assert_eq!(look("cards"), Look::Cards);
        assert_eq!(look("tree"), Look::List);
        assert_eq!(thumb_shape("cards"), (true, &[(16., 12.); 3][..]));
        for layout in LAYOUTS {
            assert!(!thumb_shape(layout).1.is_empty(), "{layout}");
        }
        assert_eq!(Tone::parse(Some("warn")), Tone::Warn);
        assert_eq!(Tone::parse(None), Tone::Plain);
    }

    #[test]
    fn a_build_marks_its_steps_in_order_and_a_failure_keeps_where_it_got() {
        let mut b = Build::new("a");
        b.mark("render");
        assert_eq!(b.reached, 2, "a step marks the ones before it");
        b.mark("validate");
        b.mark("later-core-step");
        assert_eq!(b.reached, 2, "an older or unknown step marks nothing");
        b.finish(End::Failed("no browser".into()));
        assert_eq!((b.reached, b.end.is_some()), (2, true));
        let mut ok = Build::new("a");
        ok.finish(End::Done("/r/a.pdf".into()));
        assert_eq!(ok.reached, STEPS.len());
    }

    #[test]
    fn a_row_keeps_the_slide_count_of_its_plan() {
        let mut p = plan("odd/tasks/a.md", PlanDeck::Ok);
        p.slides = Some(7);
        assert_eq!(join(vec![p], vec![])[0].slides, Some(7));
    }
}
