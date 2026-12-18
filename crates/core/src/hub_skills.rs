//! The Skills y herramientas page of the hub (#51): the two JSON reads of `aval skills` and
//! `aval mcp`, the numbers as the copy writes them and the arguments of their writes. Pure.

use serde::Deserialize;

use crate::i18n::{Locale, active_locale, format_number, t, t_with};

/// The room of one conversation, in tokens: the figure every percentage is of.
pub const ROOM: u32 = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillScope {
    Global,
    Project,
    Plugin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkillState {
    On,
    Off,
    /// Only the name is loaded; shown as read-only text.
    NameOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub scope: SkillScope,
    pub state: SkillState,
    pub path: String,
    pub tokens: u32,
    pub calls: u32,
}

/// What `aval skills --json` printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skills {
    pub window_days: u32,
    /// What the skills that are not off cost.
    pub total_tokens: u32,
    pub skills: Vec<Skill>,
}

pub fn parse_skills(json: &str) -> Result<Skills, String> {
    #[derive(Deserialize)]
    struct Row {
        name: String,
        scope: String,
        state: String,
        #[serde(default)]
        path: String,
        #[serde(default)]
        tokens: u32,
        #[serde(default)]
        calls: u32,
    }
    #[derive(Deserialize)]
    struct Report {
        #[serde(default)]
        window_days: u32,
        #[serde(default)]
        total_tokens: u32,
        #[serde(default)]
        skills: Vec<Row>,
    }
    let report: Report = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let skills = report
        .skills
        .into_iter()
        .map(|r| {
            let scope = match r.scope.as_str() {
                "global" => SkillScope::Global,
                "project" => SkillScope::Project,
                "plugin" => SkillScope::Plugin,
                other => return Err(format!("unknown skill scope {other:?}")),
            };
            let state = match r.state.as_str() {
                "on" => SkillState::On,
                "off" => SkillState::Off,
                "name-only" => SkillState::NameOnly,
                other => return Err(format!("unknown skill state {other:?}")),
            };
            Ok(Skill {
                name: r.name,
                scope,
                state,
                path: r.path,
                tokens: r.tokens,
                calls: r.calls,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Skills {
        window_days: report.window_days,
        total_tokens: report.total_tokens,
        skills,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolScope {
    User,
    Local,
    Project,
    /// A claude.ai connector: aval cannot measure it or switch it.
    Connector,
}

/// What a tool costs in every conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cost {
    Known {
        tokens: u32,
        tools: u32,
    },
    /// Not measured, or it could not be; `reason` says why when the probe tried.
    NoData {
        reason: Option<String>,
    },
}

/// One server of `aval mcp --json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    pub name: String,
    pub scope: ToolScope,
    pub transport: String,
    pub enabled: bool,
    pub cost: Cost,
    pub calls: u32,
}

/// What `aval mcp --json` printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tools {
    pub window_days: u32,
    pub servers: Vec<Tool>,
    /// Names worth switching off, biggest saving first; only with `--recommend`.
    pub recommend: Vec<String>,
}

pub fn parse_mcp(json: &str) -> Result<Tools, String> {
    #[derive(Deserialize)]
    struct CostRow {
        status: String,
        reason: Option<String>,
        #[serde(default)]
        tokens: u32,
        #[serde(default)]
        tools: u32,
    }
    #[derive(Deserialize)]
    struct Row {
        name: String,
        scope: String,
        #[serde(default)]
        transport: String,
        #[serde(default)]
        enabled: bool,
        cost: CostRow,
        #[serde(default)]
        calls_30d: u32,
    }
    #[derive(Deserialize)]
    struct Report {
        #[serde(default)]
        window_days: u32,
        #[serde(default)]
        servers: Vec<Row>,
        #[serde(default)]
        recommend: Vec<String>,
    }
    let report: Report = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let servers = report
        .servers
        .into_iter()
        .map(|r| {
            let scope = match r.scope.as_str() {
                "user" => ToolScope::User,
                "local" => ToolScope::Local,
                "project" => ToolScope::Project,
                "connector" => ToolScope::Connector,
                other => return Err(format!("unknown tool scope {other:?}")),
            };
            let cost = match r.cost.status.as_str() {
                "ok" => Cost::Known {
                    tokens: r.cost.tokens,
                    tools: r.cost.tools,
                },
                _ => Cost::NoData {
                    reason: r.cost.reason,
                },
            };
            Ok(Tool {
                name: r.name,
                scope,
                transport: r.transport,
                enabled: r.enabled,
                cost,
                calls: r.calls_30d,
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Tools {
        window_days: report.window_days,
        servers,
        recommend: report.recommend,
    })
}

/// `n` with a point (comma in en-US) between thousands, from four digits: "1.157".
pub fn thousands(locale: Locale, n: u32) -> String {
    let group = match locale {
        Locale::EsEs => '.',
        Locale::EnUs => ',',
    };
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(group);
        }
        out.push(d);
    }
    out
}

/// `tokens` as a share of one conversation's room, one decimal: "0,6 %".
pub fn percent(locale: Locale, tokens: u32) -> String {
    let share = (f64::from(tokens) * 1000.0 / f64::from(ROOM)).round() / 10.0;
    format!("{} %", format_number(locale, share, 1))
}

fn own(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| a.to_string()).collect()
}

/// The read of the Skills tab. It writes nothing.
pub fn read_skills_args() -> Vec<String> {
    own(&["skills", "--json"])
}

/// The read of the tools tab; `probe` starts each enabled server once to measure it
/// (Comprobar costes), so only that button asks for it.
pub fn read_mcp_args(probe: bool) -> Vec<String> {
    let mut args = own(&["mcp", "--json", "--recommend"]);
    if probe {
        args.push("--probe".to_string());
    }
    args
}

/// What a switch acts on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Skill(String),
    Tool(String),
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Target::Skill(n) | Target::Tool(n) => n,
        }
    }
}

/// `aval skills|mcp off|on NAME`; a name that starts with `-` follows `--`.
pub fn toggle_args(target: &Target, off: bool) -> Vec<String> {
    let verb = if off { "off" } else { "on" };
    let group = match target {
        Target::Skill(_) => "skills",
        Target::Tool(_) => "mcp",
    };
    let mut args = own(&[group, verb]);
    if target.name().starts_with('-') {
        args.push("--".to_string());
    }
    args.push(target.name().to_string());
    args
}

/// What the dialog of "¿Desactivar X?" shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    /// Tokens freed in every conversation; none for a tool nobody measured.
    pub saves: Option<u32>,
    /// What the item takes by itself, on or off; none for a tool nobody measured.
    pub costs: Option<u32>,
    /// What the family costs now, the base of the percentages.
    pub before: u32,
    /// Uses in the last days.
    pub uses: u32,
    /// The item belongs to the project: its settings live in the project, not in the home.
    pub project: bool,
    /// How many tools a measured server exposes.
    pub tools: Option<u32>,
}

impl Preview {
    /// A used item gets the warning layout of the board.
    pub fn used(&self) -> bool {
        self.uses > 0
    }
}

pub fn skill_preview(skills: &Skills, name: &str) -> Option<Preview> {
    let skill = skills.skills.iter().find(|s| s.name == name)?;
    let loads = |s: &Skill| s.state != SkillState::Off;
    Some(Preview {
        saves: Some(if loads(skill) { skill.tokens } else { 0 }),
        costs: Some(skill.tokens),
        before: skills
            .skills
            .iter()
            .filter(|s| loads(s))
            .map(|s| s.tokens)
            .sum(),
        uses: skill.calls,
        project: skill.scope == SkillScope::Project,
        tools: None,
    })
}

pub fn tool_preview(tools: &Tools, name: &str) -> Option<Preview> {
    let tool = tools.servers.iter().find(|t| t.name == name)?;
    let tokens = |t: &Tool| match t.cost {
        Cost::Known { tokens, .. } if t.enabled => tokens,
        _ => 0,
    };
    Some(Preview {
        saves: match tool.cost {
            Cost::Known { .. } => Some(tokens(tool)),
            Cost::NoData { .. } => None,
        },
        costs: match tool.cost {
            Cost::Known { tokens, .. } => Some(tokens),
            Cost::NoData { .. } => None,
        },
        before: tools.servers.iter().map(tokens).sum(),
        uses: tool.calls,
        project: tool.scope == ToolScope::Project,
        tools: match tool.cost {
            Cost::Known { tools, .. } => Some(tools),
            Cost::NoData { .. } => None,
        },
    })
}

/// The meter of the dialog: the share kept and the share moved, in percent with one decimal.
/// The bar is the larger of the two totals, so turning on draws the total after.
pub fn meter(before: u32, after: u32) -> (f32, f32) {
    let total = before.max(after);
    if total == 0 {
        return (0.0, 0.0);
    }
    let share = |n: u32| (f64::from(n) * 1000.0 / f64::from(total)).round() as f32 / 10.0;
    (share(before.min(after)), share(before.abs_diff(after)))
}

/// The mono lines of the dialog's details box: the command, where it writes, the backup, what
/// it weighs and the way back. `project` is the folder of the space, for a tool.
pub fn details(target: &Target, off: bool, p: &Preview, project: Option<&str>) -> Vec<String> {
    let locale = active_locale();
    let cmd = |off| format!("aval {}", toggle_args(target, off).join(" "));
    let (command, writes, backup, tokens) = match target {
        Target::Skill(_) => {
            let file = if p.project {
                ".claude/settings.json"
            } else {
                "~/.claude/settings.json"
            };
            (
                cmd(off),
                format!("{file} › skillOverrides"),
                format!("{file}.aval-skills.bak"),
                t_with(
                    "hub.skills.tokens",
                    &[("count", &thousands(locale, p.costs.unwrap_or(0)))],
                ),
            )
        }
        Target::Tool(_) => {
            let key = if p.project {
                "disabledMcpjsonServers"
            } else {
                "disabledMcpServers"
            };
            let command = match project {
                Some(dir) => format!("{} (MCP, {dir})", cmd(off)),
                None => cmd(off),
            };
            let tokens = match (p.costs, p.tools) {
                (Some(n), Some(tools)) => t_with(
                    "hub.skills.details.tokens_in",
                    &[
                        ("tokens", &thousands(locale, n)),
                        ("count", &tools.to_string()),
                    ],
                ),
                _ => t("hub.skills.details.unmeasured"),
            };
            (
                command,
                format!("~/.claude.json › projects › {key}"),
                "~/.claude.json.aval-mcp.bak".to_string(),
                tokens,
            )
        }
    };
    vec![
        command,
        writes,
        t_with("hub.skills.details.backup", &[("file", &backup)]),
        tokens,
        t_with("hub.skills.details.undo", &[("command", &cmd(!off))]),
    ]
}

/// How many enabled tools have no measured cost ("2 sin medir todavía").
pub fn unmeasured(tools: &Tools) -> usize {
    let no_data = |t: &&Tool| t.enabled && matches!(t.cost, Cost::NoData { .. });
    tools.servers.iter().filter(no_data).count()
}

/// The tools aval recommends switching off, in its order (biggest saving first).
pub fn recommended(tools: &Tools) -> Vec<&Tool> {
    let find = |name: &String| tools.servers.iter().find(|t| &t.name == name);
    tools.recommend.iter().filter_map(find).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SKILLS: &str = r#"{"window_days":30,"total_tokens":212,"skills":[
        {"name":"aval-plan-deck","scope":"global","state":"on","path":"/h/.claude/skills/aval-plan-deck","chars":850,"tokens":212,"calls":41},
        {"name":"engram:memory","scope":"plugin","state":"name-only","path":"/p/skills/memory","chars":700,"tokens":176,"calls":128},
        {"name":"accessibility","scope":"project","state":"off","path":".claude/skills/accessibility","chars":384,"tokens":96,"calls":0}]}"#;

    #[test]
    fn skills_json_sample_parses() {
        let skills = parse_skills(SKILLS).unwrap();
        assert_eq!((skills.window_days, skills.total_tokens), (30, 212));
        assert_eq!(skills.skills.len(), 3);
        let first = &skills.skills[0];
        assert_eq!(first.name, "aval-plan-deck");
        assert_eq!(
            (first.scope, first.state),
            (SkillScope::Global, SkillState::On)
        );
        assert_eq!((first.tokens, first.calls), (212, 41));
        assert_eq!(skills.skills[1].state, SkillState::NameOnly);
        assert_eq!(skills.skills[1].scope, SkillScope::Plugin);
        assert_eq!(skills.skills[2].state, SkillState::Off);
        assert!(parse_skills("not json").is_err());
        assert!(parse_skills(r#"{"skills":[{"name":"x","scope":"weird","state":"on","path":"","tokens":1,"calls":0}]}"#).is_err());
    }

    const MCP: &str = r#"{"window_days":30,"tokens_are":"estimate","servers":[
        {"name":"github","scope":"user","transport":"http","enabled":true,"hash":"ab","cost":{"status":"ok","tokens":3890,"tools":26},"calls_30d":9},
        {"name":"playwright","scope":"user","transport":"stdio","enabled":true,"cost":{"status":"ok","tokens":4960,"tools":21},"calls_30d":0},
        {"name":"fetch","scope":"local","project":"/r","transport":"stdio","enabled":false,"cost":{"status":"no data","reason":"timed out","tokens":0,"tools":0},"calls_30d":0},
        {"name":"claude.ai Gmail","scope":"connector","transport":"claude.ai","enabled":true,"cost":{"status":"no data","tokens":0,"tools":0},"calls_30d":3}],
        "recommend":["playwright"]}"#;

    #[test]
    fn mcp_json_sample_parses() {
        let tools = parse_mcp(MCP).unwrap();
        assert_eq!(tools.servers.len(), 4);
        let github = &tools.servers[0];
        assert_eq!(
            github.cost,
            Cost::Known {
                tokens: 3890,
                tools: 26
            }
        );
        assert_eq!(
            (github.scope, github.calls, github.enabled),
            (ToolScope::User, 9, true)
        );
        assert_eq!(
            tools.servers[2].cost,
            Cost::NoData {
                reason: Some("timed out".into())
            }
        );
        assert!(!tools.servers[2].enabled);
        assert_eq!(tools.servers[3].scope, ToolScope::Connector);
        assert_eq!(tools.servers[3].cost, Cost::NoData { reason: None });
        assert_eq!(tools.recommend, ["playwright"]);
        // Without --recommend the key is absent.
        assert!(parse_mcp(r#"{"servers":[]}"#).unwrap().recommend.is_empty());
        assert!(parse_mcp("not json").is_err());
    }

    #[test]
    fn thousands_group_from_four_digits() {
        assert_eq!(thousands(Locale::EsEs, 1157), "1.157");
        assert_eq!(thousands(Locale::EsEs, 212), "212");
        assert_eq!(thousands(Locale::EsEs, 200_000), "200.000");
        assert_eq!(thousands(Locale::EnUs, 1157), "1,157");
    }

    #[test]
    fn percent_is_of_200_000_with_one_decimal() {
        assert_eq!(percent(Locale::EsEs, 1157), "0,6 %");
        assert_eq!(percent(Locale::EsEs, 4960), "2,5 %");
        assert_eq!(percent(Locale::EsEs, 0), "0,0 %");
        assert_eq!(percent(Locale::EnUs, 1157), "0.6 %");
    }

    #[test]
    fn the_writes_name_the_skill_or_the_tool() {
        assert_eq!(read_skills_args(), ["skills", "--json"]);
        assert_eq!(read_mcp_args(false), ["mcp", "--json", "--recommend"]);
        assert_eq!(
            read_mcp_args(true),
            ["mcp", "--json", "--recommend", "--probe"]
        );
        let skill = Target::Skill("aval-tdd".into());
        assert_eq!(toggle_args(&skill, true), ["skills", "off", "aval-tdd"]);
        assert_eq!(toggle_args(&skill, false), ["skills", "on", "aval-tdd"]);
        let tool = Target::Tool("github".into());
        assert_eq!(toggle_args(&tool, true), ["mcp", "off", "github"]);
        // A name that starts with a dash stays a name.
        assert_eq!(
            toggle_args(&Target::Tool("-x".into(),), true),
            ["mcp", "off", "--", "-x"]
        );
    }

    #[test]
    fn the_preview_of_a_skill_says_what_it_saves_and_how_used_it_is() {
        let skills = parse_skills(SKILLS).unwrap();
        let p = skill_preview(&skills, "aval-plan-deck").unwrap();
        assert_eq!((p.saves, p.before, p.uses), (Some(212), 212 + 176, 41));
        assert!(p.used());
        assert!(skill_preview(&skills, "nope").is_none());
        // A skill that is already off saves nothing.
        let off = skill_preview(&skills, "accessibility").unwrap();
        assert_eq!(off.saves, Some(0));
        // Switching it on would take its own tokens, whatever its state is now.
        assert_eq!(off.costs, Some(96));
    }

    #[test]
    fn the_preview_of_a_tool_knows_when_it_was_not_measured() {
        let tools = parse_mcp(MCP).unwrap();
        let p = tool_preview(&tools, "playwright").unwrap();
        assert_eq!((p.saves, p.before, p.uses), (Some(4960), 3890 + 4960, 0));
        assert!(!p.used());
        assert_eq!(p.costs, Some(4960));
        let gmail = tool_preview(&tools, "claude.ai Gmail").unwrap();
        assert_eq!((gmail.saves, gmail.costs), (None, None));
        assert_eq!(
            unmeasured(&tools),
            1,
            "the connector; the disabled one does not count"
        );
        let names: Vec<_> = recommended(&tools)
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(names, ["playwright"]);
    }

    #[test]
    fn the_meter_keeps_what_stays_and_hatches_what_moves() {
        // aval-tdd off: 154 of 1.157 tokens; the board draws 86,7 and 13,3.
        assert_eq!(meter(1157, 1003), (86.7, 13.3));
        // Switching on: the bar is the total after, the new part is hatched.
        assert_eq!(meter(1003, 1157), (86.7, 13.3));
        assert_eq!(meter(0, 0), (0.0, 0.0));
        assert_eq!(meter(500, 500), (100.0, 0.0));
    }

    #[test]
    fn the_details_box_lists_the_change_line_by_line() {
        let skills = parse_skills(SKILLS).unwrap();
        let tdd = Target::Skill("aval-plan-deck".into());
        let p = skill_preview(&skills, "aval-plan-deck").unwrap();
        assert_eq!(
            details(&tdd, true, &p, None),
            [
                "aval skills off aval-plan-deck",
                "~/.claude/settings.json › skillOverrides",
                "copia: ~/.claude/settings.json.aval-skills.bak",
                "212 tokens",
                "deshacer: aval skills on aval-plan-deck",
            ]
        );
        // A skill of the project writes the project's settings.
        let here = Target::Skill("accessibility".into());
        let p = skill_preview(&skills, "accessibility").unwrap();
        let lines = details(&here, true, &p, None);
        assert_eq!(lines[1], ".claude/settings.json › skillOverrides");
        assert_eq!(lines[2], "copia: .claude/settings.json.aval-skills.bak");

        let tools = parse_mcp(MCP).unwrap();
        let play = Target::Tool("playwright".into());
        let p = tool_preview(&tools, "playwright").unwrap();
        assert_eq!(
            details(&play, true, &p, Some("~/code/aval-desktop")),
            [
                "aval mcp off playwright (MCP, ~/code/aval-desktop)",
                "~/.claude.json › projects › disabledMcpServers",
                "copia: ~/.claude.json.aval-mcp.bak",
                "4.960 tokens en 21 herramientas",
                "deshacer: aval mcp on playwright",
            ]
        );
        // Switching on undoes with off, and a tool nobody measured says so.
        let gmail = Target::Tool("claude.ai Gmail".into());
        let p = tool_preview(&tools, "claude.ai Gmail").unwrap();
        let lines = details(&gmail, false, &p, None);
        assert_eq!(lines[0], "aval mcp on claude.ai Gmail");
        assert_eq!(lines[3], "tokens: sin medir");
        assert_eq!(lines[4], "deshacer: aval mcp off claude.ai Gmail");
    }
}
