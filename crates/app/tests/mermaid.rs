//! The Mermaid view in an off-screen window: what it finds in a file, the
//! `s` and `y` keys, and the redraw when the file changes. A runner of its
//! own, because GPUI's Mac platform needs the main thread (see `visual.rs`).

#[cfg(target_os = "macos")]
mod cases {
    use std::sync::{Arc, Mutex};

    use aval_desktop::features::panels::diagram::{DiagramEvent, DiagramView};
    use aval_desktop_core::settings::Theme;
    use gpui::{AppContext, AssetSource, Entity, VisualTestAppContext, WindowHandle, px, size};

    struct NoAssets;
    impl AssetSource for NoAssets {
        fn load(&self, _: &str) -> gpui::Result<Option<std::borrow::Cow<'static, [u8]>>> {
            Ok(None)
        }
        fn list(&self, _: &str) -> gpui::Result<Vec<gpui::SharedString>> {
            Ok(Vec::new())
        }
    }

    const FLOW: &str = "# Doc\n\n```mermaid\nflowchart LR\nA[app] --> B(core)\n```\n";

    type Opened = (
        VisualTestAppContext,
        WindowHandle<DiagramView>,
        Entity<DiagramView>,
        tempfile::TempDir,
    );

    fn open(markdown: &str) -> Opened {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("architecture.md");
        std::fs::write(&path, markdown).unwrap();
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            Arc::new(NoAssets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        let mut entity = None;
        let window = cx
            .open_offscreen_window(size(px(900.), px(700.)), |_, cx| {
                let view = cx.new(|cx| DiagramView::new(path, Theme::Dark, cx));
                entity = Some(view.clone());
                view
            })
            .unwrap();
        let view = entity.unwrap();
        window
            .update(&mut cx, |v, window, cx| v.focus(window, cx))
            .unwrap();
        cx.run_until_parked();
        (cx, window, view, dir)
    }

    pub fn a_mermaid_block_is_drawn() {
        let (cx, _, view, _dir) = open(FLOW);
        view.read_with(&cx, |v, _| {
            assert_eq!((v.blocks(), v.drawn()), (1, 1));
        });
    }

    pub fn an_unsupported_or_broken_block_is_text_with_a_note() {
        let md =
            "```mermaid\nsequenceDiagram\nA->>B: hi\n```\n```mermaid\nflowchart TD\nA[open\n```\n";
        let (cx, _, view, _dir) = open(md);
        view.read_with(&cx, |v, _| assert_eq!((v.blocks(), v.drawn()), (2, 0)));
    }

    pub fn s_toggles_code() {
        let (mut cx, window, view, _dir) = open(FLOW);
        view.read_with(&cx, |v, _| assert!(v.code_shown(), "code starts shown"));
        cx.simulate_keystrokes(window.into(), "s");
        view.read_with(&cx, |v, _| assert!(!v.code_shown(), "s hides it"));
        cx.simulate_keystrokes(window.into(), "s");
        view.read_with(&cx, |v, _| assert!(v.code_shown(), "s shows it again"));
    }

    pub fn y_copies_source() {
        let (mut cx, window, _view, _dir) = open(FLOW);
        cx.simulate_keystrokes(window.into(), "y");
        let copied = cx.read_from_clipboard().and_then(|c| c.text());
        assert_eq!(copied.as_deref(), Some("flowchart LR\nA[app] --> B(core)"));
    }

    pub fn esc_closes_and_enter_edits_at_the_block() {
        let (mut cx, window, view, dir) = open(FLOW);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        cx.update(|cx| {
            cx.subscribe(&view, move |_, ev: &DiagramEvent, _| {
                log.lock().unwrap().push(ev.clone())
            })
            .detach()
        });
        cx.simulate_keystrokes(window.into(), "enter escape cmd-enter");
        let path = dir.path().join("architecture.md");
        assert_eq!(
            *seen.lock().unwrap(),
            vec![DiagramEvent::Edit { path, line: 3 }, DiagramEvent::Close]
        );
    }

    pub fn the_drawing_follows_the_file() {
        let (mut cx, window, view, dir) = open(FLOW);
        std::fs::write(dir.path().join("architecture.md"), "# none\n").unwrap();
        let changed = window.update(&mut cx, |v, _, cx| v.refresh(cx)).unwrap();
        assert!(changed, "a changed file is redrawn");
        view.read_with(&cx, |v, _| assert_eq!((v.blocks(), v.drawn()), (0, 0)));
        let again = window.update(&mut cx, |v, _, cx| v.refresh(cx)).unwrap();
        assert!(!again, "an unchanged file is left alone");
    }
}

fn main() {
    #[cfg(target_os = "macos")]
    {
        let cases: &[(&str, fn())] = &[
            ("a_mermaid_block_is_drawn", cases::a_mermaid_block_is_drawn),
            (
                "an_unsupported_or_broken_block_is_text_with_a_note",
                cases::an_unsupported_or_broken_block_is_text_with_a_note,
            ),
            ("s_toggles_code", cases::s_toggles_code),
            ("y_copies_source", cases::y_copies_source),
            (
                "esc_closes_and_enter_edits_at_the_block",
                cases::esc_closes_and_enter_edits_at_the_block,
            ),
            (
                "the_drawing_follows_the_file",
                cases::the_drawing_follows_the_file,
            ),
        ];
        let mut failed = 0;
        for &(name, case) in cases {
            if std::panic::catch_unwind(case).is_ok() {
                println!("test {name} ... ok");
            } else {
                failed += 1;
                println!("test {name} ... FAILED");
            }
        }
        println!(
            "\nmermaid: {} passed; {failed} failed",
            cases.len() - failed
        );
        if failed > 0 {
            std::process::exit(1);
        }
    }
    #[cfg(not(target_os = "macos"))]
    println!("mermaid: skipped, GPUI windows run on macOS only");
}
