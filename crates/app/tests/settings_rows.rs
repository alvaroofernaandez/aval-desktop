//! The rows of each drawn Settings section equal the board: copy, order and state.

mod support {
    pub mod scenes;
}

use aval_desktop::features::settings::sections::{Control, Row, rows};
use support::scenes::scenes;

fn board() -> String {
    std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../design/canvas/Settings.dc.html"),
    )
    .unwrap()
}

/// The text from `after` up to `until`, tags removed, whitespace collapsed.
fn text(s: &str, after: &str, until: &str) -> String {
    let start = s.find(after).unwrap_or_else(|| panic!("{after} not found")) + after.len();
    let raw = &s[start..start + s[start..].find(until).unwrap()];
    let mut out = String::new();
    let mut in_tag = false;
    for c in raw.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `aria-<attr>="true|false"` buttons and their labels, the pressed one starred.
fn options(chunk: &str, attr: &str, label_after: &str) -> String {
    let mut parts = Vec::new();
    for (at, _) in chunk.match_indices(attr) {
        let rest = &chunk[at..];
        let on = rest[attr.len()..].starts_with("\"true\"");
        let label = text(rest, label_after, "<");
        parts.push(if on { format!("{label}*") } else { label });
    }
    parts.join(" ")
}

fn board_row(chunk: &str) -> String {
    let title = text(chunk, "font-weight:500\">", "</div>");
    let hint = text(chunk, "color:#a3a3a3\">", "</div></div>");
    let control = if chunk.contains("role=\"radiogroup\"") {
        format!(
            "({})",
            options(chunk, "aria-checked=", "font-weight:500\">")
        )
    } else if chunk.contains("role=\"group\"") {
        format!("[{}]", options(chunk, "aria-pressed=", ">"))
    } else if chunk.contains("role=\"switch\"") {
        let on = chunk.contains("aria-checked=\"true\"");
        (if on { "on" } else { "off" }).to_string()
    } else if chunk.contains("Más pequeño") {
        text(chunk, "monospace;font-size:12px\">", "</span>")
    } else {
        let at = chunk.find("type=\"button\"").unwrap();
        format!("<{}>", text(&chunk[at..], "\">", "</button>"))
    };
    format!("{title} | {hint} | {control}")
}

fn app_row(row: &Row) -> String {
    let star = |options: &[String], selected: usize| {
        options
            .iter()
            .enumerate()
            .map(|(i, o)| {
                if i == selected {
                    format!("{o}*")
                } else {
                    o.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    let control = match &row.control {
        Control::Segmented { options, selected } => format!("[{}]", star(options, *selected)),
        Control::Cards {
            options, selected, ..
        } => format!("({})", star(options, *selected)),
        Control::Switch { on, .. } => (if *on { "on" } else { "off" }).to_string(),
        Control::Stepper { value } => value.clone(),
        Control::Button { label } | Control::OpenFile { label } => format!("<{label}>"),
        Control::Status | Control::Address | Control::Actions(_) | Control::Percent(_) => {
            String::new()
        }
        Control::Field { value } => format!("_{value}_"),
    };
    format!("{} | {} | {control}", row.title, row.hint)
}

/// #21 and #22 extend two rows beyond the board, which is not edited. Colores: the sub-copy
/// names "las demás paletas" and the cards list every palette. Fechas y números: es-ES and
/// en-US join the board's two options. The board's own options stay first.
fn extended(row: String) -> String {
    if row.starts_with("Fechas y números | ") {
        return row.replace("Sistema]", "Sistema es-ES en-US]");
    }
    if !row.starts_with("Colores | ") {
        return row;
    }
    row.replace(
        "Kanagawa añade color a las terminales.",
        "Las demás paletas añaden color a las terminales.",
    )
    .replace(
        "(Tinta* Kanagawa)",
        "(Tinta* Kanagawa Catppuccin Tokyo Night Gruvbox Dracula Nord Rosé Pine Solarized One Dark Everforest)",
    )
}

#[test]
fn drawn_sections_equal_the_board() {
    let board = board();
    let keys = [
        ("Appearance", "appearance"),
        ("Language", "language"),
        ("Motion", "motion"),
        ("Notifications", "notices"),
        ("Water", "water"),
    ];
    for (scene, section, settings) in scenes() {
        let key = keys.iter().find(|(s, _)| *s == scene).unwrap().1;
        let open = format!("<sc-if value=\"{{{{is.{key}}}}}\"");
        let block = &board[board.find(&open).unwrap()..];
        let block = &block[..block.find("</sc-if>").unwrap()];
        assert_eq!(
            section.title(),
            text(block, "font-weight:600\">", "</h3>"),
            "{scene} title"
        );
        assert_eq!(
            section.hint().as_deref(),
            Some(text(block, "color:#a3a3a3\">", "</p>").as_str()),
            "{scene} hint"
        );
        let expected: Vec<String> = block
            .split("gap:24px;border-bottom:1px solid #2e2e2e\">")
            .skip(1)
            .map(|r| extended(board_row(r)))
            .collect();
        let got: Vec<String> = rows(section, &settings).iter().map(app_row).collect();
        assert_eq!(got, expected, "{scene}");
    }
}
