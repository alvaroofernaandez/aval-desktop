//! Each row carries the settings each of its choices makes; a click saves one.

use aval_desktop::features::settings::sections::{Section, rows};
use aval_desktop_core::settings::{FontSize, Layout, Settings, WaterInterval};

#[test]
fn every_choice_is_the_settings_it_makes() {
    let s = Settings::default();
    let appearance = rows(Section::Appearance, &s);

    let mut narrow = s.clone();
    narrow.appearance.layout = Layout::Narrow;
    assert_eq!(appearance[0].picks[1], narrow);
    assert_eq!(appearance[0].picks.len(), 3);

    let sizes: Vec<u8> = appearance[3]
        .picks
        .iter()
        .map(|p| p.terminal.font_size.get())
        .collect();
    assert_eq!(sizes, [12, 14]);

    let fades = &rows(Section::Motion, &s)[1];
    let mut off = s.clone();
    off.motion.fades = !s.motion.fades;
    assert_eq!(fades.picks, [off]);

    let mut sixty = s.clone();
    sixty.water.interval_min = WaterInterval::new(60).unwrap();
    assert_eq!(rows(Section::Water, &s)[1].picks[2], sixty);
}

#[test]
fn inert_controls_pick_nothing() {
    let s = Settings::default();
    assert!(rows(Section::Notifications, &s)[0].picks.is_empty());
    assert!(rows(Section::Water, &s)[3].picks.is_empty());
}

#[test]
fn the_stepper_stops_at_its_bounds() {
    let mut s = Settings::default();
    s.terminal.font_size = FontSize::new(24).unwrap();
    let sizes: Vec<u8> = rows(Section::Appearance, &s)[3]
        .picks
        .iter()
        .map(|p| p.terminal.font_size.get())
        .collect();
    assert_eq!(sizes, [23, 24]);
}

#[test]
fn the_sounds_switch_shows_notify_toml_and_stays_disabled() {
    use aval_desktop::features::settings::sections::{Control, rows_with_sounds};
    let s = Settings::default();
    for on in [false, true] {
        let row = &rows_with_sounds(Section::Notifications, &s, on)[0];
        assert_eq!(row.control, Control::Switch { on, enabled: false });
        assert!(row.picks.is_empty());
    }
    assert_eq!(
        rows(Section::Notifications, &s)[0].control,
        Control::Switch {
            on: false,
            enabled: false
        }
    );
}
