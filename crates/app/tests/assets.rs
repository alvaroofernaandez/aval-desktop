//! `assets::Assets` serves every embedded brand mark and UI icon by path.

use aval_desktop::assets::{Assets, Icon};
use aval_desktop::brand::Brand;
use gpui::AssetSource;

fn file(path: &str) -> Vec<u8> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join(path),
    )
    .unwrap()
}

#[test]
fn every_icon_and_brand_loads_its_file() {
    for icon in Icon::ALL {
        let got = Assets.load(&icon.path()).unwrap();
        assert_eq!(
            got.as_deref(),
            Some(file(&icon.path()).as_slice()),
            "{}",
            icon.path()
        );
    }
    for brand in Brand::ALL {
        let got = Assets.load(&brand.path()).unwrap();
        assert_eq!(
            got.as_deref(),
            Some(file(&brand.path()).as_slice()),
            "{}",
            brand.path()
        );
    }
    assert_eq!(Assets.load("ui/missing.svg").unwrap(), None);
}

#[test]
fn every_ui_file_is_an_icon() {
    let mut files: Vec<String> =
        std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/ui"))
            .unwrap()
            .map(|e| format!("ui/{}", e.unwrap().file_name().to_string_lossy()))
            .collect();
    files.sort();
    let mut listed: Vec<String> = Assets
        .list("ui/")
        .unwrap()
        .iter()
        .map(|p| p.to_string())
        .collect();
    listed.sort();
    assert_eq!(listed, files);
}
