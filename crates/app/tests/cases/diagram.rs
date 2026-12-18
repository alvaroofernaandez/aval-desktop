//! Host case for the Mermaid view (#18): opened beside the panes with the
//! focus, closed by Esc, replaced by the next file.

use super::*;

pub fn a_diagram_link_opens_the_panel_beside_the_panes() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b) = (dir.path().join("a.md"), dir.path().join("b.md"));
    let flow = "```mermaid\nflowchart LR\nA --> B\n```\n";
    std::fs::write(&a, flow).unwrap();
    std::fs::write(&b, flow).unwrap();
    let (mut cx, window, frame) = open();
    let show = |cx: &mut VisualTestAppContext, path: &std::path::Path| {
        let path = path.to_path_buf();
        window
            .update(cx, |v, _, cx| v.open_diagram(path, cx))
            .unwrap();
        cx.run_until_parked();
    };
    show(&mut cx, &a);
    assert_eq!(frame.read_with(&cx, |v, cx| v.diagram_shown(cx)), Some(a));
    show(&mut cx, &b);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.diagram_shown(cx)),
        Some(b),
        "the next file replaces it"
    );
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.diagram_shown(cx)),
        None,
        "Esc closes it: it had the focus"
    );
}
