fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
        return;
    }
    aval_desktop::logging::init();
    gpui_platform::application()
        .with_assets(aval_desktop::assets::Assets)
        .run(|cx| {
            // Without them text falls back to the system fonts; the app still runs.
            if let Err(err) = aval_desktop::fonts::load(cx) {
                tracing::warn!("bundled fonts not loaded: {err}");
            }
            let (updates, theme) = aval_desktop::features::workspace::start();
            aval_desktop::features::workspace::window::open(cx, updates, theme);
        });
}
