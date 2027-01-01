//! The Guard page of the hub (#47): the 11 rules in the board's order, which of them
//! may be loosened, what a level change means and the `aval` arguments that write it. Pure.

/// What guard does when an agent runs a risky command. Declared strictest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Deny,
    Ask,
    Allow,
}

impl Level {
    pub const ALL: [Level; 3] = [Level::Deny, Level::Ask, Level::Allow];

    /// Core's word for it.
    pub fn parse(word: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.word() == word)
    }

    /// The word the CLI and core use.
    pub fn word(self) -> &'static str {
        match self {
            Level::Deny => "deny",
            Level::Ask => "ask",
            Level::Allow => "allow",
        }
    }
}

/// Who set a rule's level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    BuiltIn,
    Global,
    Project,
}

impl Layer {
    pub fn parse(word: &str) -> Option<Layer> {
        match word {
            "built-in" => Some(Layer::BuiltIn),
            "global" => Some(Layer::Global),
            "project" => Some(Layer::Project),
            _ => None,
        }
    }
}

/// A rule of the board: its id, its built-in level and whether it is in the floor set.
pub struct Spec {
    pub id: &'static str,
    pub builtin: Level,
    /// The floor set never goes looser than `builtin`.
    pub floor: bool,
}

const fn spec(id: &'static str, builtin: Level, floor: bool) -> Spec {
    Spec { id, builtin, floor }
}

/// The 11 rules, in the order of the HubGuard board.
pub const RULES: [Spec; 11] = [
    spec("rm-outside-roots", Level::Deny, false),
    spec("git-force-push", Level::Deny, false),
    spec("sql-destructive", Level::Deny, false),
    spec("docker-prune", Level::Deny, false),
    spec("kubectl-delete", Level::Deny, false),
    spec("pipe-to-shell", Level::Deny, false),
    spec("secret-read", Level::Deny, true),
    spec("env-dump", Level::Deny, true),
    spec("secrets-push", Level::Ask, true),
    spec("secrets-prod", Level::Ask, true),
    spec("guard-write", Level::Deny, true),
];

/// What guard would do with a typed command (`guard.why`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub level: Level,
    /// The rule that matched; none when nothing in the command is risky.
    pub rule: Option<String>,
    /// It runs because the exact command is in the allow-list.
    pub allowed: bool,
}

/// What a level change does to how much guard watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Same,
    /// Guard watches less: the red alertdialog.
    Loosen,
    Tighten,
}

/// Why a level cannot be set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// The floor set never goes below its built-in level.
    Floor,
    /// The project's policy set it and a user setting cannot loosen it.
    Locked,
}

/// Whether moving from `from` to `to` loosens, tightens or keeps the rule.
pub fn classify(from: Level, to: Level) -> Change {
    classify_by(from.cmp(&to))
}

/// `from.cmp(&to)`: a `to` greater than `from` loosens.
fn classify_by(order: std::cmp::Ordering) -> Change {
    match order {
        std::cmp::Ordering::Equal => Change::Same,
        std::cmp::Ordering::Less => Change::Loosen,
        std::cmp::Ordering::Greater => Change::Tighten,
    }
}

/// Why `rule` at `layer` cannot be set to `to`; none when it can.
pub fn blocked(rule: &str, layer: Layer, to: Level) -> Option<Block> {
    if layer == Layer::Project {
        return Some(Block::Locked);
    }
    let floor = RULES.iter().find(|r| r.id == rule && r.floor)?;
    (to > floor.builtin).then_some(Block::Floor)
}

/// The arguments of the level write for `rule`.
pub fn level_args(rule: &str, level: Level) -> Vec<String> {
    ["guard", "level", rule, level.word()]
        .map(String::from)
        .to_vec()
}

/// The presets of `aval guard preset`, strictest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Preset {
    Strict,
    Balanced,
    Relaxed,
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Strict, Preset::Balanced, Preset::Relaxed];

    pub fn parse(word: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Preset::Strict => "strict",
            Preset::Balanced => "balanced",
            Preset::Relaxed => "relaxed",
        }
    }
}

/// A preset change the person asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresetPlan {
    pub to: Preset,
    pub change: Change,
}

pub fn preset_plan(from: Option<Preset>, to: Preset) -> PresetPlan {
    let change = match from {
        Some(from) => classify_by(from.cmp(&to)),
        None if to == Preset::Strict => Change::Tighten,
        None => Change::Loosen,
    };
    PresetPlan { to, change }
}

pub fn preset_args(preset: Preset) -> Vec<String> {
    ["guard", "preset", preset.word()]
        .map(String::from)
        .to_vec()
}

/// One rule as core reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub level: Level,
    pub layer: Layer,
}

/// The last denied command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    /// RFC 3339.
    pub time: String,
    pub command: String,
    pub rule: String,
}

/// What `guard.levels` said, the rules in the board's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Policy {
    pub rows: Vec<Row>,
    /// `strict`, `balanced` or `relaxed`; none when no preset matches.
    pub preset: Option<String>,
    pub protected: Vec<String>,
    pub allowed: Vec<String>,
    pub last: Option<Last>,
}

impl Policy {
    /// Puts `rows` in the board's order; a rule the board does not draw goes last.
    pub fn new(mut rows: Vec<Row>) -> Policy {
        rows.sort_by_key(|r| {
            RULES
                .iter()
                .position(|s| s.id == r.id)
                .unwrap_or(RULES.len())
        });
        Policy {
            rows,
            ..Policy::default()
        }
    }
}

/// `path` with the home folder written as `~`.
pub fn tilde(path: &str, home: &str) -> String {
    match path.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
            format!("~{rest}")
        }
        _ => path.to_string(),
    }
}

/// A level change the person asked for, as the dialog shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub rule: String,
    pub from: Level,
    pub to: Level,
    pub layer: Layer,
    pub change: Change,
    /// Set when the dialog opens with its primary button disabled.
    pub blocked: Option<Block>,
}

/// The change of `row` to `to`; none when it already has that level.
pub fn plan(row: &Row, to: Level) -> Option<Plan> {
    let change = classify(row.level, to);
    (change != Change::Same).then(|| Plan {
        rule: row.id.clone(),
        from: row.level,
        to,
        layer: row.layer,
        change,
        blocked: blocked(&row.id, row.layer, to),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loosening_a_rule_needs_confirmation() {
        assert_eq!(classify(Level::Deny, Level::Ask), Change::Loosen);
        assert_eq!(classify(Level::Ask, Level::Allow), Change::Loosen);
        assert_eq!(classify(Level::Allow, Level::Deny), Change::Tighten);
        assert_eq!(classify(Level::Ask, Level::Deny), Change::Tighten);
        assert_eq!(classify(Level::Ask, Level::Ask), Change::Same);
    }

    #[test]
    fn the_floor_set_cannot_go_above_its_built_in_level() {
        let floor = |rule, to| blocked(rule, Layer::BuiltIn, to);
        assert_eq!(floor("secret-read", Level::Allow), Some(Block::Floor));
        assert_eq!(floor("secret-read", Level::Ask), Some(Block::Floor));
        assert_eq!(floor("secrets-push", Level::Allow), Some(Block::Floor));
        assert_eq!(floor("secrets-push", Level::Ask), None);
        assert_eq!(floor("secrets-push", Level::Deny), None);
        assert_eq!(floor("docker-prune", Level::Allow), None);
    }

    #[test]
    fn a_rule_the_project_set_is_locked() {
        assert_eq!(
            blocked("pipe-to-shell", Layer::Project, Level::Ask),
            Some(Block::Locked)
        );
        assert_eq!(blocked("pipe-to-shell", Layer::Global, Level::Ask), None);
    }

    fn row(id: &str, level: Level, layer: Layer) -> Row {
        Row {
            id: id.into(),
            level,
            layer,
        }
    }

    #[test]
    fn the_policy_lists_rules_in_the_board_order_and_unknown_ones_last() {
        let rows = vec![
            row("guard-write", Level::Deny, Layer::BuiltIn),
            row("future-rule", Level::Ask, Layer::Global),
            row("rm-outside-roots", Level::Deny, Layer::BuiltIn),
        ];
        let ids: Vec<_> = Policy::new(rows).rows.into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["rm-outside-roots", "guard-write", "future-rule"]);
    }

    #[test]
    fn a_plan_says_what_changes_and_whether_the_dialog_may_confirm() {
        let docker = row("docker-prune", Level::Ask, Layer::Global);
        let loosen = plan(&docker, Level::Allow).unwrap();
        assert_eq!((loosen.change, loosen.blocked), (Change::Loosen, None));
        assert_eq!(plan(&docker, Level::Deny).unwrap().change, Change::Tighten);
        assert_eq!(plan(&docker, Level::Ask), None);
        let locked = row("pipe-to-shell", Level::Deny, Layer::Project);
        let p = plan(&locked, Level::Ask).unwrap();
        assert_eq!(p.blocked, Some(Block::Locked));
    }

    #[test]
    fn the_home_folder_shows_as_a_tilde() {
        let at = |p| tilde(p, "/work/home");
        assert_eq!(at("/work/home/.config/aval/**"), "~/.config/aval/**");
        assert_eq!(at("/work/home"), "~");
        assert_eq!(at("/work/homer/x"), "/work/homer/x");
        assert_eq!(at("**/.env*"), "**/.env*");
        assert_eq!(tilde("/x", ""), "/x");
    }

    #[test]
    fn the_board_lists_eleven_rules_and_five_are_floor() {
        assert_eq!(RULES.len(), 11);
        assert_eq!(RULES.iter().filter(|r| r.floor).count(), 5);
    }

    #[test]
    fn the_level_write_names_the_rule_and_the_word() {
        assert_eq!(
            level_args("docker-prune", Level::Ask),
            ["guard", "level", "docker-prune", "ask"]
        );
        assert_eq!(Level::parse("deny"), Some(Level::Deny));
        assert_eq!(Level::parse("maybe"), None);
    }

    #[test]
    fn a_preset_write_names_the_preset_and_nothing_else() {
        assert_eq!(preset_args(Preset::Relaxed), ["guard", "preset", "relaxed"]);
        assert_eq!(Preset::parse("balanced"), Some(Preset::Balanced));
        assert_eq!(Preset::parse("custom"), None);
    }

    #[test]
    fn moving_to_a_looser_preset_needs_confirmation() {
        let from = Some(Preset::Balanced);
        assert_eq!(preset_plan(from, Preset::Relaxed).change, Change::Loosen);
        assert_eq!(preset_plan(from, Preset::Strict).change, Change::Tighten);
        assert_eq!(preset_plan(from, Preset::Balanced).change, Change::Same);
        // No preset matches: only the strictest is surely tighter.
        assert_eq!(preset_plan(None, Preset::Strict).change, Change::Tighten);
        assert_eq!(preset_plan(None, Preset::Balanced).change, Change::Loosen);
    }
}
