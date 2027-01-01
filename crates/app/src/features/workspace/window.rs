//! The workspace window: opened by `main`, fed by the link thread's updates.

use aval_desktop_core::i18n::t;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, AppContext, Bounds, Menu, MenuItem, TitlebarOptions, WeakEntity, WindowBounds,
    WindowOptions, actions, point, px, size,
};

use super::Started;
use super::frame::{FrameModel, FrameView};
use super::link::{Update, Workspace};
use crate::features::app_life::updater::Updater;
use crate::features::history::store::history_path;
use crate::features::keys::state::Keys;
use crate::theme::motion::Prefs;

actions!(app, [Quit]);

/// The app menu: its Quit asks like Cmd+Q does.
fn install_menu(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| {
        let Some(window) = cx
            .windows()
            .into_iter()
            .find_map(|w| w.downcast::<FrameView>())
        else {
            cx.quit();
            return;
        };
        let asked = window.update(cx, |view, window, cx| {
            let may = view.guard_quit(window, cx);
            if may {
                cx.quit();
            }
        });
        if asked.is_err() {
            cx.quit();
        }
    });
    cx.set_menus([Menu::new("aval").items([MenuItem::action(t("app_life.menu.quit"), Quit)])]);
}

/// Looks for an update once the window exists.
fn check_for_update(view: &gpui::Entity<FrameView>, cx: &mut App) {
    view.update(cx, |view, cx| view.check_update(cx));
}

/// The board's window size.
const WIDTH: f32 = 1280.;
const HEIGHT: f32 = 820.;

/// Applies each of `updates` to the workspace and redraws `view` with it, until
/// the window closes or the link thread ends.
pub fn follow(view: WeakEntity<FrameView>, mut updates: UnboundedReceiver<Update>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut ws = Workspace::default();
        while let Some(update) = updates.next().await {
            // A panel holds the person's draft: the frame keeps it, not `ws`.
            if let Update::Panel(ui) = update {
                if view.update(cx, |v, cx| v.on_ui_shown(ui, cx)).is_err() {
                    break;
                }
                continue;
            }
            // Run updates are the plan view's: the window is not rebuilt for them.
            let run = match &update {
                Update::Runs(runs) => Some(view.update(cx, |v, cx| v.on_runs(runs.clone(), cx))),
                Update::RunChanged { run, removed } => {
                    Some(view.update(cx, |v, cx| v.on_run_changed(run.clone(), *removed, cx)))
                }
                _ => None,
            };
            match run {
                Some(Ok(())) => continue,
                Some(Err(_)) => break,
                None => {}
            }
            ws.on(update);
            if view
                .update(cx, |v, cx| v.set_workspace(ws.clone(), cx))
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

/// Opens the window, drawn in `theme` and fed by `updates`. Closing the last
/// window quits the app; core keeps running.
pub fn open(cx: &mut App, started: Started) {
    let Started {
        updates,
        theme,
        motion,
        core,
        state,
        notifications,
        water,
        welcome,
    } = started;
    Prefs::apply(&motion, cx);
    install_menu(cx);
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(WIDTH), px(HEIGHT)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some("aval".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(12.))),
        }),
        ..WindowOptions::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        let first = FrameModel::new(&Workspace::default(), None, None);
        let view = cx.new(|_| {
            let view = FrameView::new(first, theme)
                .with_keys(Keys::load())
                .with_home(std::env::var("HOME").ok())
                .with_updater(Updater::live(state.clone()))
                .with_notifications(notifications)
                .with_water(water)
                .with_history(history_path(|k| std::env::var(k).ok()));
            let view = match state {
                Some(path) => view.with_state(path),
                None => view,
            };
            let view = match welcome {
                Some(config) => view.with_onboarding(config),
                None => view,
            };
            match core {
                Some((socket, font_size)) => view.with_core(socket, font_size),
                None => view,
            }
        });
        check_for_update(&view, cx);
        // The close button asks like Cmd+Q: a working agent keeps the window open.
        let guarded = view.clone();
        window.on_window_should_close(cx, move |window, cx| {
            guarded.update(cx, |view, cx| view.guard_quit(window, cx))
        });
        view
    });
    cx.spawn(async move |cx| match opened.await {
        Ok(window) => {
            let view = window.update(cx, |_, _, cx| cx.entity().downgrade());
            if let Ok(view) = view {
                cx.update(|cx| {
                    follow(view, updates, cx);
                    cx.activate(true);
                });
            }
        }
        Err(err) => tracing::error!("the window did not open: {err}"),
    })
    .detach();
}
