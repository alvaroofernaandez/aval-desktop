//! The first-run welcome over the window (#24): mounts the panel, runs its
//! checks and its scan off the UI thread, saves what it chooses and opens the
//! first space. The rules are in `aval_desktop_core::onboarding`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aval_desktop_core::onboarding::{Check, Project, Setup};
use aval_desktop_core::settings::{KeyStyle, Theme};
use aval_desktop_protocol::spawn::login_env;
use futures::future::Either;
use gpui::{AppContext, Context, Entity, PathPromptOptions, Subscription, Window};

use super::FrameView;
use crate::features::onboarding::checks::{self, Inputs};
use crate::features::onboarding::persist;
use crate::features::onboarding::scan;
use crate::features::onboarding::view::{OnboardingEvent, OnboardingView};
use crate::features::workspace::commands::{Cmd, Reply};
use crate::theme::motion::Prefs;

/// How long the login shell may take to give its environment.
const LOGIN_SHELL: Duration = Duration::from_secs(5);

/// What the welcome needs from the window, set before the first render.
pub struct Config {
    /// `desktop.toml`.
    pub settings: PathBuf,
    /// Core's socket, for the `hello` check.
    pub socket: PathBuf,
    /// The home folder, where the scan looks.
    pub home: PathBuf,
    /// `core.aval_path`, when set.
    pub aval_path: Option<PathBuf>,
    pub keys: KeyStyle,
    /// The environment `aval version` runs with; none asks the login shell.
    pub env: Option<HashMap<String, String>>,
}

pub struct Mount {
    pub(super) view: Entity<OnboardingView>,
    _events: Subscription,
}

/// The welcome's state in the frame: asked for, or on screen.
#[derive(Default)]
pub struct Welcome {
    pub(super) config: Option<Config>,
    pub(super) wanted: bool,
    pub(super) mount: Option<Mount>,
}

impl FrameView {
    /// Shows the welcome on the first render.
    pub fn with_onboarding(mut self, config: Config) -> Self {
        self.welcome.config = Some(config);
        self.welcome.wanted = true;
        self
    }

    /// The welcome's view, while it is on screen.
    pub fn onboarding_view(&self) -> Option<Entity<OnboardingView>> {
        self.welcome.mount.as_ref().map(|m| m.view.clone())
    }

    /// Whether the welcome is on screen.
    pub fn onboarding_open(&self) -> bool {
        self.welcome.mount.is_some()
    }

    /// "Ver la bienvenida" in the palette: the welcome again, intro included.
    pub(super) fn reopen_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.welcome.mount.is_some() {
            return;
        }
        if self.welcome.config.is_none() {
            return;
        }
        self.welcome.wanted = true;
        self.mount_welcome(window, cx);
    }

    /// Mounts the welcome when it was asked for and is not on screen yet.
    pub(super) fn mount_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.welcome.wanted) || self.welcome.mount.is_some() {
            return;
        }
        let Some(config) = &self.welcome.config else {
            return;
        };
        let intro = Prefs::get(cx).logo_animates();
        let setup = Setup::new(self.theme, config.keys).with_intro(intro);
        let view = cx.new(|_| OnboardingView::new(setup));
        let events = cx.subscribe_in(
            &view,
            window,
            |this, _, event: &OnboardingEvent, window, cx| this.on_welcome(event, window, cx),
        );
        self.welcome.mount = Some(Mount {
            view,
            _events: events,
        });
        self.run_checks(window, cx);
        self.run_scan(window, cx);
    }

    fn on_welcome(&mut self, event: &OnboardingEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            OnboardingEvent::Skip => self.finish_welcome(None, window, cx),
            OnboardingEvent::Open(project) => self.finish_welcome(project.clone(), window, cx),
            OnboardingEvent::Retry => self.run_checks(window, cx),
            OnboardingEvent::Theme(theme) => self.welcome_theme(*theme, cx),
            OnboardingEvent::Keys(style) => {
                self.save_welcome(|path| persist::set_keys(path, *style))
            }
            OnboardingEvent::TryLeader => self.act("leader.open", window, cx),
            OnboardingEvent::ChooseAval => self.choose_aval(window, cx),
            OnboardingEvent::ChooseFolder => self.choose_folder(window, cx),
        }
        cx.notify();
    }

    /// The theme applies to the whole window at once and is saved.
    fn welcome_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        self.save_welcome(|path| persist::set_theme(path, theme));
        self.rebuild(cx);
    }

    fn save_welcome(
        &self,
        write: impl FnOnce(&Path) -> std::io::Result<Option<aval_desktop_core::settings::Settings>>,
    ) {
        let Some(config) = &self.welcome.config else {
            return;
        };
        match write(&config.settings) {
            Ok(Some(_)) => {}
            Ok(None) => tracing::warn!("{} is invalid: not saved", config.settings.display()),
            Err(err) => tracing::warn!("{} not saved: {err}", config.settings.display()),
        }
    }

    /// Runs the four checks off the UI thread and shows what they find.
    fn run_checks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = &self.welcome.config else {
            return;
        };
        let (socket, pinned) = (config.socket.clone(), config.aval_path.clone());
        let env = config.env.clone();
        cx.spawn_in(window, async move |this, cx| {
            let check = cx
                .background_executor()
                .spawn(async move { checks_now(&socket, pinned.as_deref(), env) })
                .await;
            this.update(cx, |view, cx| view.welcome_checked(check, cx))
                .ok();
        })
        .detach();
    }

    fn welcome_checked(&mut self, check: Check, cx: &mut Context<Self>) {
        if let Some(mount) = &self.welcome.mount {
            mount.view.update(cx, |v, cx| {
                v.setup.finish_checks(check);
                cx.notify();
            });
        }
    }

    fn run_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(config) = &self.welcome.config else {
            return;
        };
        let roots = scan::roots(&config.home);
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { scan::scan(&roots, &scan::today()) })
                .await;
            this.update(cx, |view, cx| {
                if let Some(mount) = &view.welcome.mount {
                    mount.view.update(cx, |v, cx| {
                        v.setup.set_projects(found);
                        cx.notify();
                    });
                }
            })
            .ok();
        })
        .detach();
    }

    /// "Elegir dónde está aval…": a file picker; the choice is saved as
    /// `core.aval_path` and the checks run again.
    fn choose_aval(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |view, window, cx| {
                view.save_welcome(|file| persist::set_aval_path(file, &path));
                if let Some(config) = &mut view.welcome.config {
                    config.aval_path = Some(path);
                }
                if let Some(mount) = &view.welcome.mount {
                    mount.view.update(cx, |v, cx| {
                        v.setup.retry();
                        cx.notify();
                    });
                }
                view.run_checks(window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// "Elegir otra carpeta…": a folder picker; the folder joins the list, chosen.
    fn choose_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let project = cx
                .background_executor()
                .spawn(async move { scan::project(&path, &scan::today()) })
                .await;
            this.update(cx, |view, cx| {
                if let Some(mount) = &view.welcome.mount {
                    mount.view.update(cx, |v, cx| {
                        let mut all = v.setup.projects.clone();
                        all.retain(|p| p.path != project.path);
                        all.insert(0, project);
                        v.setup.set_projects(all);
                        cx.notify();
                    });
                }
            })
            .ok();
        })
        .detach();
    }

    /// Finished or skipped: it never shows again, and a chosen project opens.
    fn finish_welcome(
        &mut self,
        project: Option<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_welcome(persist::mark_seen);
        self.welcome.mount = None;
        self.focus_pending = true;
        if let Some(project) = project {
            self.open_first_space(project, window, cx);
        }
        cx.notify();
    }

    /// The new-space path of #4 with the project's folder: a space named for
    /// the folder, then its first tab there.
    fn open_first_space(&mut self, project: Project, window: &mut Window, cx: &mut Context<Self>) {
        let Some(caller) = self.guard.caller.clone() else {
            tracing::warn!("no core wired: {} not opened", project.path);
            return;
        };
        let limit = self.guard.timeout;
        cx.spawn_in(window, async move |this, cx| {
            let ask = |cmd: Cmd, cx: &mut gpui::AsyncWindowContext| {
                let task = caller(cx.background_executor(), cmd);
                let timer = cx.background_executor().timer(limit);
                async move {
                    match futures::future::select(task, timer).await {
                        Either::Left((reply, _)) => reply,
                        Either::Right(_) => Reply::Failed("core did not answer".into()),
                    }
                }
            };
            let reply = ask(Cmd::NewSpace { name: project.name }, cx).await;
            let Reply::Space(space) = reply else {
                tracing::warn!("the first space was not created: {reply:?}");
                return;
            };
            let tab = Cmd::NewTab {
                workspace: space.clone(),
                cwd: project.path,
                size: None,
            };
            let reply = ask(tab, cx).await;
            if let Reply::Failed(why) = &reply {
                tracing::warn!("the first tab was not created: {why}");
            }
            if let Reply::Tab(tab) = reply {
                this.update(cx, |view, cx| {
                    view.selection.pick_tab(&tab);
                    view.focus_pending = true;
                    // The tree may hold the tab already: redraw on it now.
                    view.rebuild(cx);
                })
                .ok();
            }
        })
        .detach();
    }
}

/// The checks of step 1, with the login shell's `PATH` and environment.
fn checks_now(socket: &Path, pinned: Option<&Path>, env: Option<HashMap<String, String>>) -> Check {
    let env = env.unwrap_or_else(|| {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        login_env(Path::new(&shell), LOGIN_SHELL).unwrap_or_else(|| std::env::vars().collect())
    });
    let path = env.get("PATH").map_or("", String::as_str);
    checks::run(&Inputs {
        pinned,
        path,
        env: &env,
        socket,
    })
}
