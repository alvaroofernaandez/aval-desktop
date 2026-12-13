use aval_desktop_core::settings::*;

#[test]
fn defaults() {
    let s = Settings::default();
    assert_eq!(s.appearance.layout, Layout::Full);
    assert_eq!(s.appearance.theme, Theme::System);
    assert_eq!(s.appearance.colors, Colors::Ink);
    assert_eq!(s.terminal.font_size.get(), 13);
    assert_eq!(s.language.app, AppLanguage::Es);
    assert_eq!(s.language.formats, Formats::System);
    assert_eq!(s.motion.reduce, ReduceMotion::System);
    assert!(s.motion.fades);
    assert!(s.motion.cursor_blink);
    assert!(s.motion.logo_animation);
    assert!(s.notifications.toast_on_done);
    assert!(s.notifications.unread_badge);
    assert!(!s.water.enabled);
    assert_eq!(s.water.interval_min.get(), 45);
    assert!(s.water.wait_for_agent);
    assert!(!s.onboarding.seen);
    assert_eq!(s.core.aval_path, "");
}

#[test]
fn a_missing_file_gives_the_defaults() {
    let loaded = Loaded::from_text(None);
    assert_eq!(loaded.settings, Settings::default());
    assert_eq!(loaded.invalid, None);
}

#[test]
fn missing_keys_take_their_default() {
    let loaded = Loaded::from_text(Some("[terminal]\nfont_size = 15\n"));
    assert_eq!(loaded.settings.terminal.font_size.get(), 15);
    assert_eq!(loaded.settings.appearance, Settings::default().appearance);
    assert_eq!(loaded.invalid, None);
}

#[test]
fn an_invalid_file_gives_defaults_and_is_never_saved_over() {
    for text in [
        "not toml [",
        "appearance = 3",
        "[appearance]\ntheme = \"blue\"",
        "[water]\ninterval_min = 50",
        "[terminal]\nfont_size = 40",
        "[terminal]\nfont_size = 8",
    ] {
        let loaded = Loaded::from_text(Some(text));
        assert_eq!(loaded.settings, Settings::default(), "{text}");
        assert!(loaded.invalid.is_some(), "{text}");
        assert_eq!(loaded.render(&Settings::default()), None, "{text}");
    }
}

#[test]
fn unknown_keys_and_their_values_survive_a_save() {
    let text = "[appearance]\ntheme = \"dark\"\nfuture = 1\n\n[extra]\nx = \"y\"\n";
    let loaded = Loaded::from_text(Some(text));
    let mut changed = loaded.settings.clone();
    changed.terminal.font_size = FontSize::new(16).unwrap();
    let saved = loaded.render(&changed).unwrap();

    let table: toml::Table = saved.parse().unwrap();
    assert_eq!(table["appearance"]["future"].as_integer(), Some(1));
    assert_eq!(table["extra"]["x"].as_str(), Some("y"));
    let again = Loaded::from_text(Some(&saved));
    assert_eq!(again.settings, changed);
    assert_eq!(again.settings.appearance.theme, Theme::Dark);
}

#[test]
fn values_are_the_documented_strings() {
    let mut s = Settings::default();
    s.appearance.layout = Layout::Narrow;
    s.motion.reduce = ReduceMotion::Always;
    s.water.interval_min = WaterInterval::new(90).unwrap();
    let saved = Loaded::from_text(None).render(&s).unwrap();
    let table: toml::Table = saved.parse().unwrap();
    assert_eq!(table["appearance"]["layout"].as_str(), Some("narrow"));
    assert_eq!(table["motion"]["reduce"].as_str(), Some("always"));
    assert_eq!(table["water"]["interval_min"].as_integer(), Some(90));
    assert_eq!(table["language"]["formats"].as_str(), Some("system"));
    assert_eq!(WaterInterval::new(50), None);
    assert_eq!(FontSize::new(25), None);
}

#[test]
fn reduce_motion_resolves_system_always_never() {
    assert!(reduce_motion(ReduceMotion::System, true));
    assert!(!reduce_motion(ReduceMotion::System, false));
    assert!(reduce_motion(ReduceMotion::Always, false));
    assert!(reduce_motion(ReduceMotion::Always, true));
    assert!(!reduce_motion(ReduceMotion::Never, true));
    assert!(!reduce_motion(ReduceMotion::Never, false));
}

#[test]
fn keys_style_defaults_to_standard_and_reads_vim() {
    assert_eq!(Settings::default().keys.style, KeyStyle::Standard);
    let loaded = Loaded::from_text(Some("[keys]\nstyle = \"vim\""));
    assert_eq!(loaded.settings.keys.style, KeyStyle::Vim);
    let bad = Loaded::from_text(Some("[keys]\nstyle = \"emacs\""));
    assert!(bad.invalid.is_some());
}

#[test]
fn keys_style_is_written_under_its_own_table() {
    let loaded = Loaded::from_text(None);
    let mut s = Settings::default();
    s.keys.style = KeyStyle::Vim;
    let text = loaded.render(&s).unwrap();
    let table: toml::Table = text.parse().unwrap();
    assert_eq!(table["keys"]["style"].as_str(), Some("vim"));
}

#[test]
fn unknown_palette_loads_as_ink() {
    let loaded = Loaded::from_text(Some(
        "[appearance]\ncolors = \"neon\"\nlayout = \"narrow\"\n",
    ));
    assert_eq!(loaded.invalid, None);
    assert_eq!(loaded.settings.appearance.colors, Colors::Ink);
    assert_eq!(loaded.settings.appearance.layout, Layout::Narrow);
}

#[test]
fn unknown_language_loads_as_es() {
    let loaded = Loaded::from_text(Some("[language]\napp = \"fr\"\nformats = \"fr-FR\"\n"));
    assert_eq!(loaded.invalid, None);
    assert_eq!(loaded.settings.language.app, AppLanguage::Es);
    assert_eq!(loaded.settings.language.formats, Formats::System);
}

#[test]
fn every_palette_name_round_trips() {
    let names = [
        "ink",
        "kanagawa",
        "catppuccin",
        "tokyo-night",
        "gruvbox",
        "dracula",
        "nord",
        "rose-pine",
        "solarized",
        "one-dark",
        "everforest",
    ];
    assert_eq!(Colors::ALL.len(), names.len());
    for (colors, name) in Colors::ALL.iter().zip(names) {
        let text = format!("[appearance]\ncolors = \"{name}\"\n");
        let loaded = Loaded::from_text(Some(&text));
        assert_eq!(loaded.settings.appearance.colors, *colors, "{name}");
        let mut s = Settings::default();
        s.appearance.colors = *colors;
        let saved: toml::Table = Loaded::from_text(None).render(&s).unwrap().parse().unwrap();
        assert_eq!(saved["appearance"]["colors"].as_str(), Some(name));
    }
}

#[test]
fn formats_read_and_write_the_locales() {
    for (name, want) in [
        ("app", Formats::App),
        ("system", Formats::System),
        ("es-ES", Formats::EsEs),
        ("en-US", Formats::EnUs),
    ] {
        let text = format!("[language]\nformats = \"{name}\"\n");
        let loaded = Loaded::from_text(Some(&text));
        assert_eq!(loaded.settings.language.formats, want, "{name}");
        let mut s = Settings::default();
        s.language.formats = want;
        let saved: toml::Table = Loaded::from_text(None).render(&s).unwrap().parse().unwrap();
        assert_eq!(saved["language"]["formats"].as_str(), Some(name));
    }
}

#[test]
fn editor_template_expands_without_shell() {
    let argv = editor_argv(
        "code --goto {path}:{line}:{col}",
        "/w/my repo/a.rs",
        8,
        Some(3),
    );
    assert_eq!(argv, vec!["code", "--goto", "/w/my repo/a.rs:8:3"]);
    // Quotes group words; nothing is expanded or run by a shell.
    let argv = editor_argv("ed '--name=a b' \"{path}\" $HOME `x`", "/p.rs", 1, None);
    assert_eq!(argv, vec!["ed", "--name=a b", "/p.rs", "$HOME", "`x`"]);
    // No column: 1.
    assert_eq!(
        editor_argv("e {line}:{col}", "/p", 4, None),
        vec!["e", "4:1"]
    );
}

#[test]
fn an_empty_editor_command_opens_the_path_with_no_line() {
    assert_eq!(Settings::default().editor.command, "");
    assert_eq!(
        editor_argv("", "/p/a.rs", 9, Some(2)),
        vec!["open", "/p/a.rs"]
    );
    assert_eq!(
        editor_argv("  ", "/p/a.rs", 9, None),
        vec!["open", "/p/a.rs"]
    );
}

#[test]
fn editor_command_is_read_from_the_file() {
    let loaded = Loaded::from_text(Some("[editor]\ncommand = \"zed {path}:{line}\"\n"));
    assert_eq!(loaded.settings.editor.command, "zed {path}:{line}");
}
