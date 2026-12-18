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
    match to.cmp(&from) {
        std::cmp::Ordering::Equal => Change::Same,
        std::cmp::Ordering::Greater => Change::Loosen,
        std::cmp::Ordering::Less => Change::Tighten,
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
}
