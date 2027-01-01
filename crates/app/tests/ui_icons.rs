//! The UI icons in `assets/ui/` are the boards' inline Lucide icons.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Each icon's file name, the board that draws it and a path start unique to
/// it on that board.
const ICONS: [(&str, &str, &str); 42] = [
    ("list-checks", "SessionChips", "M13 5h8"),
    ("shrink", "SessionChips", "m15 15 6 6m-6-6"),
    ("gear", "Settings", "M9.671 4.136"),
    ("search", "Settings", "m21 21-4.34-4.34"),
    ("x", "Settings", "M18 6 6 18"),
    ("sun", "Settings", "M12 2v2"),
    ("keyboard", "Settings", "M10 8h.01"),
    ("languages", "Settings", "m5 8 6 6"),
    ("sparkle", "Settings", "M11.017 2.814"),
    ("bell", "Settings", "M10.268 21"),
    ("glass-water", "Settings", "M5.116 4.104"),
    ("plug", "Settings", "M12 22v-5"),
    ("check", "Settings", "M20 6 9 17l-5-5"),
    ("square-terminal", "TitleBar", "m7 11 2-2-2-2"),
    ("bot", "TitleBar", "M12 8V4H8"),
    ("file-plus", "TitleBar", "M6 22a2 2 0 0 1-2-2V4"),
    ("plus", "TitleBar", "M5 12h14"),
    ("columns-2", "TitleBar", "M12 3v18"),
    ("command", "TitleBar", "M15 6v12a3 3"),
    ("panel-right", "TitleBar", "M15 3v18"),
    ("chevron-down", "Sidebar", "m6 9 6 6 6-6"),
    ("chevron-right", "Sidebar", "m9 18 6-6-6-6"),
    ("presentation", "Sidebar", "M2 3h20"),
    ("shield-check", "Modals", "M20 13c0 5-3.5"),
    ("triangle-alert", "Modals", "m21.73 18-8-14"),
    ("trash-2", "Modals", "M3 6h18"),
    ("circle-arrow-up", "AppLife", "m16 12-4-4-4 4"),
    ("rotate-ccw", "AppLife", "M3 12a9 9 0 1 0 9-9"),
    ("chevron-up", "Review", "m18 15-6-6-6 6"),
    ("message-square", "Review", "M22 17a2 2 0 0 1-2 2H6.828"),
    ("send", "Review", "M14.536 21.686"),
    ("file-text", "HubSkills", "M10 9H8"),
    ("lock", "HubSkills", "M7 11V7a5 5 0 0 1 10 0v4"),
    ("undo-2", "HubSkills", "M9 14 4 9l5-5"),
    ("gauge", "HubSkills", "m12 14 4-4"),
    ("clock", "HubSkills", "M12 6v6l4 2"),
    ("info", "HubSkills", "M12 16v-4"),
    ("loader-circle", "Transcript", "M21 12a9 9 0 1 1-6.219-8.56"),
    ("circle-x", "Transcript", "m15 9-6 6"),
    ("external-link", "Transcript", "M15 3h6v6"),
    ("power", "HubSkills", "M12 2v10"),
    ("git-branch", "ModalsDestructive", "M15 6a9"),
];

/// The children of the board's `<svg>` holding `marker`, whitespace-normalised.
fn board_icon(board: &str, marker: &str) -> String {
    let board =
        fs::read_to_string(root().join(format!("../../design/canvas/{board}.dc.html"))).unwrap();
    let at = board
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} not on the {board} board"));
    let open = board[..at].rfind("<svg").unwrap();
    let body_start = open + board[open..].find('>').unwrap() + 1;
    let end = at + board[at..].find("</svg>").unwrap();
    normalise(&board[body_start..end])
}

fn normalise(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn every_ui_icon_equals_the_board() {
    for (name, board, marker) in ICONS {
        let file = root().join(format!("assets/ui/{name}.svg"));
        let svg = fs::read_to_string(&file).unwrap_or_else(|_| panic!("{name}.svg missing"));
        let open_end = svg.find('>').unwrap();
        let open = &svg[..open_end];
        for attr in [
            "xmlns=\"http://www.w3.org/2000/svg\"",
            "viewBox=\"0 0 24 24\"",
            "fill=\"none\"",
            "stroke-width=\"2\"",
            "stroke-linecap=\"round\"",
            "stroke-linejoin=\"round\"",
        ] {
            assert!(open.contains(attr), "{name}: no {attr}");
        }
        let body = normalise(&svg[open_end + 1..svg.rfind("</svg>").unwrap()]);
        assert_eq!(body, board_icon(board, marker), "{name}");
    }
}
