//! The UI icons in `assets/ui/` are the Settings board's inline Lucide icons.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Each icon's file name and a path start unique to it on the board.
const ICONS: [(&str, &str); 11] = [
    ("gear", "M9.671 4.136"),
    ("search", "m21 21-4.34-4.34"),
    ("x", "M18 6 6 18"),
    ("sun", "M12 2v2"),
    ("keyboard", "M10 8h.01"),
    ("languages", "m5 8 6 6"),
    ("sparkle", "M11.017 2.814"),
    ("bell", "M10.268 21"),
    ("glass-water", "M5.116 4.104"),
    ("plug", "M12 22v-5"),
    ("check", "M20 6 9 17l-5-5"),
];

/// The children of the board's `<svg>` holding `marker`, whitespace-normalised.
fn board_icon(marker: &str) -> String {
    let board = fs::read_to_string(root().join("../../design/canvas/Settings.dc.html")).unwrap();
    let at = board
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} not on the board"));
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
    for (name, marker) in ICONS {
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
        assert_eq!(body, board_icon(marker), "{name}");
    }
}
