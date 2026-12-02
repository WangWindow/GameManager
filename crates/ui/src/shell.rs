//! Window startup, controller state, navigation, and the desktop shell.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::input::{InputEvent, InputState};
use gamemanager_ui_kit::backend::component::{Icon, Sizable as _, StyledExt as _, TitleBar};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::px;
use gamemanager_ui_kit::backend::{
    AnyElement, AppContext as _, Bounds, Context, Entity, ExternalPaths, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render,
    Styled as _, Subscription, Window, WindowBounds, WindowDecorations, WindowOptions,
};
use smol::Timer;

use gamemanager_api::{
    ApiError, Component, ComponentSummary, DesignSystem, Event, GameSummary, LaunchExit,
    LaunchOutcome, Level, LibrarySort, LibraryView, Message, OperationProgress, Preferences,
    ProfileSummary, PythonSummary, RunnerKind, ScanRequest, ScanSelection, Snapshot,
    ThemePreference, WinePrefixSummary, WineSummary,
};

use gamemanager_ui_components as ui;
use gamemanager_ui_components::feedback::{
    NotificationType, ProgressState, progress as progress_bar, toast,
};
use gamemanager_ui_components::overlays::{DialogEntrance, WindowExt as _};
use gamemanager_ui_components::theme::{ColorExt, STATUS_BAR_HEIGHT, UiTheme, active};
use gamemanager_ui_components::{AppButton, Style, palettes::Theme};
use gamemanager_ui_kit::assets::Assets;

use super::controls::{blocked_reason, wine_prefix_name};
use super::dialog::DialogBody;
use super::forms::{EditorForm, EntryPick, ExclusionDraft, ScanForm};
use super::library::library_page;
use super::paths::{
    self, DATA_ROOT, LIBRARY_FILE, LOG_FILE, PROFILES, PYTHON_BIN, PYTHON_DIR, PathCache, RUNTIMES,
    WINE_DEFAULT,
};
use super::progress::{ProgressScope, ProgressView, scope_for};
use super::scan::{add_exclusion, remove_exclusion, reset_exclusions};

/// Settings tabs mirror the grouped management surface in the dialog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SettingsTab {
    #[default]
    General,
    Components,
    Python,
    Profiles,
    Maintenance,
}

/// The lazy profile listing behind the Profiles tab.
///
/// Large profile size walks run here, outside the global operation gate, so the
/// rest of the application stays usable while the list is being read. A
/// generation counter drops results from an older tab visit.
#[derive(Default)]
pub(super) struct ProfilesState {
    pub(super) items: Vec<ProfileSummary>,
    pub(super) pending: bool,
    pub(super) loaded: bool,
    pub(super) error: Option<String>,
    generation: u64,
}

impl ProfilesState {
    pub(super) fn begin(&mut self) -> u64 {
        self.pending = true;
        self.error = None;
        self.generation = self.generation.wrapping_add(1);
        self.generation
    }

    /// Applies only the newest request. Returns false for a stale response.
    pub(super) fn finish(&mut self, generation: u64, result: Result<Event, ApiError>) -> bool {
        if generation != self.generation {
            return false;
        }
        self.pending = false;
        match result {
            Ok(Event::ProfilesListed(items)) => {
                self.items = items;
                self.loaded = true;
                self.error = None;
            }
            Ok(_) => self.error = Some("Unexpected profile response".into()),
            Err(error) => self.error = Some(error.to_string()),
        }
        true
    }
}

/// The one modal currently owning draft state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogKind {
    Game,
    Scan,
    Settings,
}

/// Opens the desktop shell with one application context.
///
/// # Errors
///
/// Returns an error when Wayland or window creation is unavailable.
pub fn run(context: Arc<dyn gamemanager_api::Context>) -> io::Result<()> {
    if gamemanager_ui_kit::backend::guess_compositor() != "Wayland" {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the desktop requires an active Wayland session; use --help for command-line usage",
        ));
    }
    let (failure, startup_result) = std::sync::mpsc::sync_channel::<String>(1);
    gamemanager_ui_kit::backend::application()
        .with_assets(Assets)
        .run(move |cx| {
            ui::init(cx, Style::default(), Theme::default());
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    gpui::size(px(1180.0), px(780.0)),
                    cx,
                ))),
                window_min_size: Some(gpui::size(px(720.0), px(520.0))),
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some("io.choco.gamemanager".into()),
                ..TitleBar::window_options()
            };
            if let Err(error) =
                gamemanager_ui_kit::backend::open_window(options, cx, |window, cx| {
                    cx.new(|cx| Desktop::new(context.clone(), window, cx))
                })
            {
                failure
                    .send(error.to_string())
                    .expect("startup receiver outlives the event loop");
                cx.quit();
            }
        });
    match startup_result.try_recv() {
        Ok(message) => Err(io::Error::other(message)),
        Err(std::sync::mpsc::TryRecvError::Empty | std::sync::mpsc::TryRecvError::Disconnected) => {
            Ok(())
        }
    }
}

/// Controller state. Rendering only reads this snapshot; writes go through
/// [`Message`] and the asynchronous work seam.
pub(super) struct Desktop {
    pub(super) context: Arc<dyn gamemanager_api::Context>,
    pub(super) games: Vec<GameSummary>,
    pub(super) components: Vec<ComponentSummary>,
    pub(super) profiles: ProfilesState,
    pub(super) wine: WineSummary,
    pub(super) wine_list: Vec<WinePrefixSummary>,
    pub(super) python: PythonSummary,
    pub(super) covers: HashMap<u64, PathBuf>,
    pub(super) preferences: Preferences,
    pub(super) data_root: PathBuf,
    pub(super) log_path: PathBuf,
    pub(super) query: String,
    pub(super) runner_filter: Option<RunnerKind>,
    pub(super) selected: Option<u64>,
    pub(super) dialog: Option<DialogKind>,
    pub(super) settings_tab: SettingsTab,
    pub(super) editor: Option<EditorForm>,
    pub(super) scan: Option<ScanForm>,
    pub(super) busy: Option<String>,
    pub(super) progress: Option<ProgressView>,
    progress_scope: Option<ProgressScope>,
    pub(super) error: Option<String>,
    pub(super) status: String,
    launch_generation: u64,
    pub(super) loaded: bool,
    pub(super) search: Entity<InputState>,
    pub(super) new_prefix: Entity<InputState>,
    pub(super) new_prefix_error: Option<String>,
    pub(super) settings_exclusion: ExclusionDraft,
    pub(super) paths: PathCache,
    pub(super) focus: FocusHandle,
    _search_subscription: Subscription,
    _prefix_subscription: Subscription,
}

impl Desktop {
    fn new(
        context: Arc<dyn gamemanager_api::Context>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        window.set_window_title("GameManager");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search games"));
        let search_subscription =
            cx.subscribe_in(&search, window, |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.query = input.read(cx).value().to_string();
                    cx.notify();
                }
            });
        let new_prefix = cx.new(|cx| InputState::new(window, cx).placeholder("New prefix name"));
        let prefix_subscription =
            cx.subscribe_in(&new_prefix, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) && this.new_prefix_error.is_some() {
                    this.new_prefix_error = None;
                    cx.notify();
                }
            });
        let mut app = Self {
            context,
            games: Vec::new(),
            components: Vec::new(),
            profiles: ProfilesState::default(),
            wine: WineSummary {
                directory: PathBuf::new(),
                ready: false,
            },
            wine_list: Vec::new(),
            python: PythonSummary {
                directory: PathBuf::new(),
                interpreter: PathBuf::new(),
                version: String::new(),
                uv_version: String::new(),
                ready: false,
            },
            covers: HashMap::new(),
            preferences: Preferences::default(),
            data_root: PathBuf::new(),
            log_path: PathBuf::new(),
            query: String::new(),
            runner_filter: None,
            selected: None,
            dialog: None,
            settings_tab: SettingsTab::General,
            editor: None,
            scan: None,
            busy: None,
            progress: None,
            progress_scope: None,
            error: None,
            status: String::new(),
            launch_generation: 0,
            loaded: false,
            search,
            new_prefix,
            new_prefix_error: None,
            settings_exclusion: ExclusionDraft::new("New exclusion regex", window, cx),
            paths: PathCache::default(),
            focus: cx.focus_handle(),
            _search_subscription: search_subscription,
            _prefix_subscription: prefix_subscription,
        };
        app.refresh(window, cx);
        app
    }

    /// Dispatches one message off-thread, polling progress at a human pace.
    fn work(
        &mut self,
        label: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        message: Message,
        finished: impl FnOnce(&mut Self, Result<Event, ApiError>, &mut Window, &mut Context<Self>)
        + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label.into());
        self.progress = None;
        self.progress_scope = scope_for(&message);
        self.error = None;
        cx.notify();

        let latest = Arc::new(Mutex::new(None::<OperationProgress>));
        let done = Arc::new(AtomicBool::new(false));
        let context = self.context.clone();
        let worker = {
            let context = context.clone();
            let latest = latest.clone();
            let done = done.clone();
            cx.background_spawn(async move {
                let result = context.dispatch_with_progress(message, &mut |update| {
                    if let Ok(mut slot) = latest.lock() {
                        *slot = Some(update);
                    }
                });
                done.store(true, Ordering::Release);
                result
            })
        };

        cx.spawn_in(window, {
            let latest = latest.clone();
            let done = done.clone();
            async move |this, cx| {
                loop {
                    Timer::after(Duration::from_millis(100)).await;
                    let update = latest.lock().ok().and_then(|mut slot| slot.take());
                    let finished = done.load(Ordering::Acquire);
                    if let Some(update) = update {
                        let view = ProgressView::from(update);
                        let _ = this.update_in(cx, |this, _, cx| {
                            if !finished && this.progress.as_ref() != Some(&view) {
                                this.progress = Some(view);
                                cx.notify();
                            }
                        });
                    }
                    if finished {
                        break;
                    }
                }
            }
        })
        .detach();

        cx.spawn_in(window, async move |this, cx| {
            let result = worker.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                this.progress = None;
                this.progress_scope = None;
                finished(this, result, window, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn loaded(&self) -> bool {
        self.loaded
    }

    pub(super) fn busy(&self) -> bool {
        self.busy.is_some()
    }

    /// The current progress when it belongs to the given component.
    pub(super) fn progress_for_component(&self, component: Component) -> Option<&ProgressView> {
        match self.progress_scope {
            Some(ProgressScope::Component(owner)) if owner == component => self.progress.as_ref(),
            _ => None,
        }
    }

    /// The current progress when managed Python itself is the operation.
    pub(super) fn progress_for_python(&self) -> Option<&ProgressView> {
        match self.progress_scope {
            Some(ProgressScope::Python) => self.progress.as_ref(),
            _ => None,
        }
    }

    fn apply_snapshot(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        self.covers = snapshot
            .games
            .iter()
            .filter_map(|game| game.cover_image.clone().map(|cover| (game.id, cover)))
            .collect();
        self.games = snapshot.games;
        self.components = snapshot.components;
        self.wine = snapshot.wine;
        self.wine_list = snapshot.wine_list;
        self.python = snapshot.python;
        self.preferences = snapshot.preferences;
        self.data_root = snapshot.data_root;
        self.log_path = snapshot.log_path;
        self.loaded = true;
        if !self.games.iter().any(|game| Some(game.id) == self.selected) {
            self.selected = self.games.first().map(|game| game.id);
        }
        self.sync_paths(window, cx);
        self.apply_theme(cx);
    }

    fn sync_paths(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let data_root = self.data_root.clone();
        let log_path = self.log_path.clone();
        let wine = self.wine.directory.clone();
        let python_dir = self.python.directory.clone();
        let python_bin = self.python.interpreter.clone();
        self.paths.sync(DATA_ROOT, &data_root, window, cx);
        self.paths
            .sync(LIBRARY_FILE, &data_root.join("library.toml"), window, cx);
        self.paths
            .sync(PROFILES, &data_root.join("profiles"), window, cx);
        self.paths
            .sync(RUNTIMES, &data_root.join("runtimes"), window, cx);
        self.paths.sync(LOG_FILE, &log_path, window, cx);
        self.paths.sync(WINE_DEFAULT, &wine, window, cx);
        self.paths.sync(PYTHON_DIR, &python_dir, window, cx);
        self.paths.sync(PYTHON_BIN, &python_bin, window, cx);
        let prefixes: Vec<_> = self
            .wine_list
            .iter()
            .map(|prefix| (prefix.id.clone(), prefix.directory.clone()))
            .collect();
        for (id, directory) in prefixes {
            self.paths
                .sync(paths::wine_prefix(&id), &directory, window, cx);
        }
        let components: Vec<_> = Component::ALL
            .into_iter()
            .map(|component| {
                let directory = self
                    .components
                    .iter()
                    .find(|status| status.component == component)
                    .map(|status| status.directory.clone())
                    .unwrap_or_else(|| component.directory(&self.data_root));
                (component.key(), directory)
            })
            .collect();
        for (key, directory) in components {
            self.paths
                .sync(paths::component(key), &directory, window, cx);
        }
    }

    pub(super) fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.work(
            "Loading library…",
            window,
            cx,
            Message::Snapshot,
            |this, result, window, cx| match result {
                Ok(Event::Snapshot(snapshot)) => {
                    this.apply_snapshot(*snapshot, window, cx);
                    this.error = None;
                    this.status.clear();
                }
                Ok(_) => this.fail("Unexpected snapshot response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    /// Re-reads the snapshot after a prefix operation while keeping the
    /// operation's message and any error visible.
    fn refresh_preserving(
        &mut self,
        error: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some("Refreshing…".into());
        self.progress = None;
        self.progress_scope = None;
        cx.notify();
        let context = self.context.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { context.dispatch(Message::Snapshot) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Event::Snapshot(snapshot)) => {
                        this.apply_snapshot(*snapshot, window, cx);
                        this.error = error;
                    }
                    Ok(_) => {
                        this.error = Some("Unexpected snapshot response".into());
                    }
                    Err(failure) => {
                        this.error = Some(failure.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fail(&mut self, message: impl Into<String>, _: &mut Window, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        cx.notify();
    }

    fn apply_theme(&self, cx: &mut Context<Self>) {
        let style = style_for(self.preferences.style);
        let theme = palette_for(self.preferences.theme);
        let current = active(cx);
        if current.style != style || current.color.theme != theme {
            ui::install(cx, style, theme);
        }
    }

    fn notify(
        &self,
        kind: NotificationType,
        message: impl Into<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = *active(cx);
        window.push_notification(toast(kind, &theme, message.into()), cx);
    }

    fn open_dialog(
        &mut self,
        title: &'static str,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        let app = cx.entity();
        let body = cx.new(|cx| DialogBody::new(app.clone(), cx));
        window.open_dialog(cx, move |dialog, _, _| {
            let app = app.clone();
            dialog
                .title(title)
                .entrance(DialogEntrance::None)
                .width(px(width))
                .child(body.clone())
                .on_close(move |_, _, cx| {
                    let app = app.clone();
                    cx.defer(move |cx| {
                        app.update(cx, Self::clear_dialog);
                    });
                })
        });
        cx.notify();
    }

    /// A programmatic close does not call the kit's `on_close` callback.
    pub(super) fn dismiss_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        self.clear_dialog(cx);
    }

    fn clear_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.editor = None;
        self.scan = None;
        self.error = None;
        cx.notify();
    }

    /// Returns the filtered, sorted library used by the grid or list.
    pub(super) fn visible(&self) -> Vec<&GameSummary> {
        let query = self.query.trim().to_lowercase();
        let mut games: Vec<_> = self
            .games
            .iter()
            .filter(|game| {
                (query.is_empty()
                    || game.title.to_lowercase().contains(&query)
                    || game.entry.to_string_lossy().to_lowercase().contains(&query))
                    && self.runner_filter.is_none_or(|kind| game.runner == kind)
            })
            .collect();
        match self.preferences.sort {
            LibrarySort::Title => {
                games.sort_by_key(|game| game.title.to_lowercase());
            }
            LibrarySort::Added => {
                games.sort_by_key(|game| std::cmp::Reverse(game.id));
            }
            LibrarySort::Runner => {
                games.sort_by(|a, b| {
                    a.runner
                        .label()
                        .cmp(b.runner.label())
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
        }
        games
    }

    pub(super) fn select_game(&mut self, id: u64, cx: &mut Context<Self>) {
        self.selected = Some(id);
        cx.notify();
    }

    pub(super) fn launch(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let game = self.games.iter().find(|game| game.id == id);
        if let Some(reason) = game.and_then(|game| blocked_reason(self, game)) {
            self.notify(NotificationType::Warning, reason, window, cx);
            return;
        }
        let runner = game.map(|game| game.runner);
        let umu = runner == Some(RunnerKind::Umu);
        self.launch_generation = self.launch_generation.wrapping_add(1);
        let generation = self.launch_generation;
        let label = if umu {
            "Starting UMU…"
        } else {
            "Starting game…"
        };
        self.busy = Some(label.into());
        self.error = None;
        cx.notify();

        let (send_exit, receive_exit) = smol::channel::bounded(1);
        let context = self.context.clone();
        let worker = cx.background_spawn(async move {
            context.launch_with_exit(
                id,
                Box::new(move |exit| {
                    let _ = send_exit.try_send(exit);
                }),
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = worker.await;
            let launched = this.update_in(cx, |this, window, cx| {
                // Release the operation gate after the initial check, not
                // when the runner eventually exits.
                this.busy = None;
                cx.notify();
                match result {
                    Ok(Event::Launched { title, outcome }) => {
                        if umu && let Ok(exit) = receive_exit.try_recv() {
                            this.report_launch_exit(runner, &title, exit, true, window, cx);
                            return None;
                        }
                        let (kind, status) = match outcome {
                            LaunchOutcome::Started => {
                                (NotificationType::Success, format!("Started {title}"))
                            }
                            LaunchOutcome::HandedOff => {
                                let launcher = if umu { "UMU" } else { "Launcher" };
                                let message = format!(
                                    "{launcher} started for {title}; game startup not confirmed"
                                );
                                (NotificationType::Info, message)
                            }
                        };
                        this.status = status.clone();
                        this.notify(kind, status.clone(), window, cx);
                        Some((title, status))
                    }
                    Ok(_) => {
                        this.status = "Unexpected launch response".into();
                        this.notify(NotificationType::Error, this.status.clone(), window, cx);
                        None
                    }
                    Err(error) => {
                        this.status = "Could not start game".into();
                        this.notify(NotificationType::Error, error.to_string(), window, cx);
                        None
                    }
                }
            });
            if let Ok(Some((title, status))) = launched
                && let Ok(exit) = receive_exit.recv().await
            {
                let _ = this.update_in(cx, |this, window, cx| {
                    let latest = this.launch_generation == generation && this.status == status;
                    this.report_launch_exit(runner, &title, exit, latest, window, cx);
                });
            }
        })
        .detach();
    }

    fn report_launch_exit(
        &mut self,
        runner: Option<RunnerKind>,
        title: &str,
        exit: Result<LaunchExit, ApiError>,
        update_status: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let umu = runner == Some(RunnerKind::Umu);
        let launcher = runner.map_or("Runner", RunnerKind::label);
        let (kind, message) = match exit {
            Ok(exit) if !exit.success => (
                NotificationType::Error,
                format!(
                    "{launcher} exited with {} for {title}. See the launch log.",
                    exit.status
                ),
            ),
            Ok(_) if umu => (
                NotificationType::Info,
                format!("UMU session ended for {title}"),
            ),
            Ok(_) => return,
            Err(error) => (
                NotificationType::Warning,
                format!("Could not determine the {launcher} exit status for {title}: {error}"),
            ),
        };
        if update_status {
            self.status = message.clone();
            cx.notify();
        }
        self.notify(kind, message, window, cx);
    }

    pub(super) fn reveal_launch_log(&self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.games.iter().find(|game| game.id == id) else {
            return;
        };
        let path = game.profile.join("launch.log");
        if path.is_file() {
            cx.reveal_path(&path);
        } else {
            self.notify(
                NotificationType::Info,
                "No launch log has been recorded for this game.",
                window,
                cx,
            );
        }
    }

    pub(super) fn remove(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let app = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .title("Remove from library?")
                .entrance(DialogEntrance::None)
                .description("Game files, profiles, and saves will be preserved.")
                .ok_text("Remove")
                .cancel_text("Cancel")
                .on_ok(move |_, window, cx| {
                    app.update(cx, |this, cx| {
                        this.work(
                            "Removing entry…",
                            window,
                            cx,
                            Message::RemoveGame { id },
                            |this, result, window, cx| match result {
                                Ok(Event::GameRemoved { .. }) => {
                                    if this.dialog == Some(DialogKind::Game) {
                                        this.dismiss_dialog(window, cx);
                                    }
                                    this.refresh(window, cx);
                                }
                                Ok(_) => this.fail("Unexpected removal response", window, cx),
                                Err(error) => this.fail(error.to_string(), window, cx),
                            },
                        );
                    });
                    true
                })
        });
    }

    /// Confirms and removes one unused profile.
    ///
    /// The UI only exposes this for rows without a game title, but the backend
    /// revalidates that the profile is genuinely unused before removing
    /// anything. A failure reloads the list in case the row was stale.
    pub(super) fn delete_unused_profile(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || self.profiles.pending {
            return;
        }
        let Some(profile) = self
            .profiles
            .items
            .iter()
            .find(|profile| profile.id == id)
            .cloned()
        else {
            return;
        };
        if profile.game_title.is_some() {
            self.notify(
                NotificationType::Warning,
                "This profile belongs to a game and cannot be deleted here.",
                window,
                cx,
            );
            return;
        }
        if !profile.exists {
            self.notify(
                NotificationType::Warning,
                "This profile folder is not available to delete.",
                window,
                cx,
            );
            return;
        }
        let app = cx.entity();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let app = app.clone();
            alert
                .title(format!("Delete unused profile {id}?"))
                .entrance(DialogEntrance::None)
                .description(
                    "This permanently removes the profile folder and every save inside it. \
                     Close any game that may still be using it first. This cannot be undone.",
                )
                .ok_text("Delete profile")
                .ok_variant(gpui::component::button::ButtonVariant::Danger)
                .cancel_text("Cancel")
                .show_cancel(true)
                .on_ok(move |_, window, cx| {
                    app.update(cx, |this, cx| {
                        this.work(
                            "Deleting unused profile…",
                            window,
                            cx,
                            Message::RemoveOrphanProfile { id },
                            move |this, result, window, cx| match result {
                                Ok(Event::OrphanProfileRemoved { .. }) => {
                                    this.status = format!("Deleted unused profile {id}");
                                    this.notify(
                                        NotificationType::Success,
                                        this.status.clone(),
                                        window,
                                        cx,
                                    );
                                    this.load_profiles(window, cx);
                                }
                                Ok(_) => {
                                    this.fail("Unexpected profile response", window, cx);
                                    this.load_profiles(window, cx);
                                }
                                Err(error) => {
                                    let message = error.to_string();
                                    this.notify(
                                        NotificationType::Error,
                                        message.clone(),
                                        window,
                                        cx,
                                    );
                                    this.fail(message, window, cx);
                                    this.load_profiles(window, cx);
                                }
                            },
                        );
                    });
                    true
                })
        });
    }

    pub(super) fn open_editor(
        &mut self,
        id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || self.dialog.is_some() {
            return;
        }
        let game = id.and_then(|id| self.games.iter().find(|game| game.id == id));
        self.editor = Some(EditorForm::new(game, window, cx));
        self.dialog = Some(DialogKind::Game);
        self.open_dialog(
            if id.is_some() {
                "Game settings"
            } else {
                "Add game"
            },
            dialog_width(window, 760.0),
            window,
            cx,
        );
    }

    pub(super) fn save_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(form) = &self.editor else {
            return;
        };
        let draft = form.draft(cx);
        let message = match form.id {
            Some(id) => Message::UpdateGame { id, draft },
            None => Message::AddGame(draft),
        };
        self.work(
            "Saving game…",
            window,
            cx,
            message,
            |this, result, window, cx| match result {
                Ok(Event::GameSaved { id }) => {
                    this.selected = Some(id);
                    this.dismiss_dialog(window, cx);
                    this.refresh(window, cx);
                }
                Ok(_) => this.fail("Unexpected save response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn browse_entry(
        &mut self,
        mode: EntryPick,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(mode.prompt());
        self.busy = Some("Choosing entry…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Some(form) = this.editor_mut()
                        {
                            form.entry.update(cx, |input, cx| {
                                input.set_value(path.to_string_lossy().into_owned(), window, cx)
                            });
                            if form.title.read(cx).value().trim().is_empty() {
                                let title = GameSummary::title_for(&path);
                                form.title
                                    .update(cx, |input, cx| input.set_value(title, window, cx));
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn browse_cover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose cover image".into()),
        });
        self.busy = Some("Choosing cover…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Some(form) = this.editor_mut()
                        {
                            form.cover.update(cx, |input, cx| {
                                input.set_value(path.to_string_lossy().into_owned(), window, cx)
                            });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn browse_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose working directory".into()),
        });
        self.busy = Some("Choosing directory…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Some(form) = this.editor_mut()
                        {
                            form.root.update(cx, |input, cx| {
                                input.set_value(path.to_string_lossy().into_owned(), window, cx)
                            });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn browse_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose command".into()),
        });
        self.busy = Some("Choosing command…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Some(form) = this.editor_mut()
                        {
                            form.command.update(cx, |input, cx| {
                                input.set_value(path.to_string_lossy().into_owned(), window, cx)
                            });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn editor_mut(&mut self) -> Option<&mut EditorForm> {
        self.editor.as_mut()
    }

    pub(super) fn set_runner(&mut self, runner: RunnerKind, cx: &mut Context<Self>) {
        if let Some(form) = self.editor.as_mut() {
            form.runner = runner;
            form.explicit_runner = true;
        }
        cx.notify();
    }

    pub(super) fn set_wine_prefix(&mut self, prefix: Option<String>, cx: &mut Context<Self>) {
        if let Some(form) = self.editor.as_mut() {
            form.wine_prefix = prefix;
        }
        cx.notify();
    }

    pub(super) fn open_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.dialog.is_some() {
            return;
        }
        self.scan = Some(ScanForm::new(self.preferences.scan.clone(), window, cx));
        self.dialog = Some(DialogKind::Scan);
        self.open_dialog("Scan folder", dialog_width(window, 820.0), window, cx);
    }

    pub(super) fn choose_scan_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose folder to scan".into()),
        });
        self.busy = Some("Choosing folder…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next()
                            && let Some(scan) = this.scan.as_mut()
                        {
                            scan.set_directory(path, window, cx);
                            this.start_scan(window, cx);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn start_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(scan) = &self.scan else {
            return;
        };
        let Some(directory) = scan.directory.clone() else {
            return;
        };
        let options = scan.options();
        if let Some(scan) = self.scan.as_mut() {
            scan.scanned = false;
            scan.scanning = true;
            scan.candidates.clear();
            scan.selected.clear();
            scan.entry.clear();
        }
        self.work(
            "Scanning folder…",
            window,
            cx,
            Message::Scan(ScanRequest { directory, options }),
            |this, result, window, cx| match result {
                Ok(Event::Scanned(candidates)) => {
                    if let Some(scan) = this.scan.as_mut() {
                        scan.selected = candidates
                            .iter()
                            .map(|candidate| !candidate.duplicate)
                            .collect();
                        scan.entry = vec![0; candidates.len()];
                        scan.candidates = candidates;
                        scan.scanned = true;
                        scan.scanning = false;
                    }
                }
                Ok(_) => {
                    if let Some(scan) = this.scan.as_mut() {
                        scan.scanning = false;
                    }
                    this.fail("Unexpected scan response", window, cx);
                }
                Err(error) => {
                    if let Some(scan) = this.scan.as_mut() {
                        scan.scanning = false;
                    }
                    this.fail(error.to_string(), window, cx);
                }
            },
        );
    }

    pub(super) fn import_scan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(scan) = &self.scan else {
            return;
        };
        let selections = scan
            .candidates
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !candidate.duplicate && scan.selected.get(*index).copied().unwrap_or(false)
            })
            .map(|(index, candidate)| ScanSelection {
                candidate: candidate.clone(),
                entry: scan.entry.get(index).copied().unwrap_or(0),
            })
            .collect::<Vec<_>>();
        if selections.is_empty() {
            return;
        }
        self.work(
            "Importing selected games…",
            window,
            cx,
            Message::Import(selections),
            |this, result, window, cx| match result {
                Ok(Event::Imported { count }) => {
                    this.status = format!("Imported {count} games");
                    this.notify(NotificationType::Success, this.status.clone(), window, cx);
                    this.dismiss_dialog(window, cx);
                    this.refresh(window, cx);
                }
                Ok(_) => this.fail("Unexpected import response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    /// Imports paths handed over by the platform's real file-drop event.
    ///
    /// Direct import is deliberately narrow: the application decides which
    /// files and package directories it recognizes, and reports the rest as
    /// skipped. An ordinary folder of games still belongs in Scan.
    pub(super) fn import_dropped_paths(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            cx.notify();
            return;
        }
        if self.dialog.is_some() {
            self.notify(
                NotificationType::Info,
                "Close the open dialog before importing dropped items.",
                window,
                cx,
            );
            cx.notify();
            return;
        }
        if self.busy.is_some() {
            self.notify(
                NotificationType::Warning,
                "Finish the current task before importing dropped items.",
                window,
                cx,
            );
            cx.notify();
            return;
        }
        if !self.loaded {
            self.notify(
                NotificationType::Warning,
                "Refresh the library before importing dropped items.",
                window,
                cx,
            );
            cx.notify();
            return;
        }
        let count = paths.len();
        let label = if count == 1 {
            "Importing dropped item…".to_owned()
        } else {
            format!("Importing {count} dropped items…")
        };
        self.work(
            label,
            window,
            cx,
            Message::ImportPaths(paths),
            |this, result, window, cx| match result {
                Ok(Event::PathsImported {
                    added,
                    duplicates,
                    skipped,
                }) => {
                    let summary = import_paths_summary(added, duplicates, skipped);
                    this.status = summary.clone();
                    let kind = match (added, skipped) {
                        (0, 0) => NotificationType::Info,
                        (0, _) => NotificationType::Warning,
                        _ => NotificationType::Success,
                    };
                    this.notify(kind, summary, window, cx);
                    if added > 0 {
                        this.refresh_preserving(None, window, cx);
                    }
                }
                Ok(_) => this.fail("Unexpected import response", window, cx),
                Err(error) => {
                    let message = error.to_string();
                    this.notify(NotificationType::Error, message.clone(), window, cx);
                    this.fail(message, window, cx);
                }
            },
        );
    }

    pub(super) fn save_scan_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(scan) = &self.scan else {
            return;
        };
        let options = scan.options();
        let mut preferences = self.preferences.clone();
        preferences.scan = options;
        self.save_preferences(preferences, window, cx);
    }

    /// Adds the settings draft as a scan exclusion and persists it.
    pub(super) fn add_settings_exclusion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let typed = self
            .settings_exclusion
            .input
            .read(cx)
            .value()
            .trim()
            .to_owned();
        let mut preferences = self.preferences.clone();
        match add_exclusion(&mut preferences.scan.exclude, &typed) {
            Ok(()) => {
                self.settings_exclusion.clear(window, cx);
                self.save_preferences(preferences, window, cx);
            }
            Err(message) => {
                self.settings_exclusion.error = Some(message);
                cx.notify();
            }
        }
    }

    /// Removes one persisted scan exclusion.
    pub(super) fn remove_settings_exclusion(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || index >= self.preferences.scan.exclude.len() {
            return;
        }
        let mut preferences = self.preferences.clone();
        remove_exclusion(&mut preferences.scan.exclude, index);
        self.settings_exclusion.error = None;
        self.save_preferences(preferences, window, cx);
    }

    /// Restores the built-in exclusion rules and persists them.
    pub(super) fn reset_settings_exclusions(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let mut preferences = self.preferences.clone();
        reset_exclusions(&mut preferences.scan.exclude);
        self.settings_exclusion.error = None;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.dialog.is_some() {
            return;
        }
        self.dialog = Some(DialogKind::Settings);
        self.settings_tab = SettingsTab::General;
        self.open_dialog("Settings", dialog_width(window, 840.0), window, cx);
    }

    /// Switches settings tabs and loads profiles only when that tab opens.
    pub(super) fn select_settings_tab(
        &mut self,
        tab: SettingsTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings_tab == tab {
            return;
        }
        self.settings_tab = tab;
        cx.notify();
        if tab == SettingsTab::Profiles {
            self.load_profiles(window, cx);
        }
    }

    /// Reads the unified profile list without taking the global operation lock.
    ///
    /// A request already in flight is left alone. Results are generation-tagged
    /// so closing and reopening Settings can never apply an older listing over a
    /// newer one.
    pub(super) fn load_profiles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.profiles.pending {
            return;
        }
        let generation = self.profiles.begin();
        cx.notify();
        let context = self.context.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { context.dispatch(Message::ListProfiles) })
                .await;
            let _ = this.update_in(cx, |this, _, cx| {
                if this.profiles.finish(generation, result) {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn prepare_wine(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.work(
            "Preparing the default Wine prefix…",
            window,
            cx,
            Message::PrepareWine,
            |this, result, window, cx| match result {
                Ok(Event::WinePrepared(wine)) => {
                    this.wine = wine;
                    this.status = "Default Wine prefix ready".into();
                    this.notify(NotificationType::Success, this.status.clone(), window, cx);
                    this.refresh_preserving(None, window, cx);
                }
                Ok(_) => this.fail("Unexpected Wine preparation response", window, cx),
                Err(error) => {
                    let message = error.to_string();
                    this.notify(
                        NotificationType::Error,
                        format!("Default Wine prefix failed: {message}"),
                        window,
                        cx,
                    );
                    this.status = "Default Wine prefix needs attention".into();
                    this.refresh_preserving(Some(message), window, cx);
                }
            },
        );
    }

    pub(super) fn prepare_wine_prefix(
        &mut self,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.new_prefix_error = None;
        let label = format!("Preparing Wine prefix “{id}”…");
        self.work(
            label,
            window,
            cx,
            Message::PrepareWinePrefix { id: id.clone() },
            move |this, result, window, cx| match result {
                Ok(Event::WinePrefixPrepared(prefix)) => {
                    this.wine_list.retain(|item| item.id != prefix.id);
                    this.wine_list.push(prefix.clone());
                    this.wine_list.sort_by(|a, b| a.id.cmp(&b.id));
                    let typed = this.new_prefix.read(cx).value().trim().to_owned();
                    if typed == prefix.id {
                        this.new_prefix
                            .update(cx, |input, cx| input.set_value("", window, cx));
                    }
                    this.status =
                        format!("Wine prefix “{}” ready", wine_prefix_name(Some(&prefix.id)));
                    this.notify(NotificationType::Success, this.status.clone(), window, cx);
                    this.refresh_preserving(None, window, cx);
                }
                Ok(_) => this.fail("Unexpected Wine prefix response", window, cx),
                Err(error) => {
                    let message = error.to_string();
                    this.notify(
                        NotificationType::Error,
                        format!("Wine prefix failed: {message}"),
                        window,
                        cx,
                    );
                    this.status = format!("Wine prefix “{id}” needs attention");
                    let typed = this.new_prefix.read(cx).value().trim().to_owned();
                    if typed == id {
                        this.new_prefix_error = Some(message.clone());
                    }
                    this.refresh_preserving(Some(message), window, cx);
                }
            },
        );
    }

    pub(super) fn create_wine_prefix(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_prefix.read(cx).value().trim().to_owned();
        if let Err(error) = gamemanager_api::validate_wine_prefix_id(&id) {
            self.new_prefix_error = Some(error.to_string());
            cx.notify();
            return;
        }
        if self.wine_list.iter().any(|prefix| prefix.id == id) {
            self.new_prefix_error = Some("A prefix with this name already exists.".into());
            cx.notify();
            return;
        }
        self.prepare_wine_prefix(id, window, cx);
    }

    pub(super) fn run_wine_tool(
        &mut self,
        id: Option<String>,
        program: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let tool = program
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Wine configuration".into());
        self.work(
            format!("Starting {tool}…"),
            window,
            cx,
            Message::RunWineTool { id, program },
            move |this, result, window, cx| match result {
                Ok(Event::WineToolStarted) => {
                    this.status = format!("Handed {tool} to UMU; startup not confirmed");
                    this.notify(NotificationType::Info, this.status.clone(), window, cx);
                }
                Ok(_) => this.fail("Unexpected Wine tool response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn choose_wine_program(
        &mut self,
        id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a Windows program".into()),
        });
        self.busy = Some("Choosing a Windows program…".into());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver
                .await
                .map_err(|error| error.to_string())
                .and_then(|result| result.map_err(|error| error.to_string()));
            let _ = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(Some(paths)) => {
                        if let Some(path) = paths.into_iter().next() {
                            this.run_wine_tool(id.clone(), Some(path), window, cx);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => this.fail(error, window, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn install_python(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.work(
            "Installing managed Python…",
            window,
            cx,
            Message::InstallPython,
            |this, result, window, cx| match result {
                Ok(Event::PythonInstalled(python)) => {
                    this.python = python;
                    this.status = "Managed Python installed".into();
                    this.notify(NotificationType::Success, this.status.clone(), window, cx);
                    this.refresh_preserving(None, window, cx);
                }
                Ok(_) => this.fail("Unexpected Python response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn save_preferences(
        &mut self,
        preferences: Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.work(
            "Saving preferences…",
            window,
            cx,
            Message::SavePreferences(preferences),
            |this, result, window, cx| match result {
                Ok(Event::PreferencesSaved(preferences)) => {
                    this.preferences = preferences;
                    this.apply_theme(cx);
                    this.status = "Preferences saved".into();
                }
                Ok(_) => this.fail("Unexpected preference response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn component_action(
        &mut self,
        component: Component,
        action: gamemanager_api::ComponentAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() {
            return;
        }
        let component_label = component.label();
        let label = match action {
            gamemanager_api::ComponentAction::Install => {
                format!("Installing {}…", component.label())
            }
            gamemanager_api::ComponentAction::Update => {
                format!("Updating {}…", component.label())
            }
            gamemanager_api::ComponentAction::Remove => {
                format!("Removing {}…", component.label())
            }
        };
        self.work(
            label,
            window,
            cx,
            Message::Component { component, action },
            move |this, result, window, cx| match result {
                Ok(Event::ComponentChanged(summary)) => {
                    if let Some(existing) = this
                        .components
                        .iter_mut()
                        .find(|item| item.component == summary.component)
                    {
                        *existing = summary;
                    }
                    this.status = format!("{component_label} updated");
                    this.refresh_preserving(None, window, cx);
                }
                Ok(_) => this.fail("Unexpected component response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn set_sort(
        &mut self,
        sort: LibrarySort,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.sort == sort {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.sort = sort;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn set_view(
        &mut self,
        view: LibraryView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.view == view {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.view = view;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn set_compact_grid(
        &mut self,
        compact: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.compact_grid == compact {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.compact_grid = compact;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn set_theme(
        &mut self,
        theme: ThemePreference,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.theme == theme {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.theme = theme;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn set_style(
        &mut self,
        style: DesignSystem,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.style == style {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.style = style;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn clear_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.work(
            "Clearing diagnostic log…",
            window,
            cx,
            Message::ClearLog,
            |this, result, window, cx| match result {
                Ok(Event::LogCleared) => {
                    this.status = "Diagnostic log cleared".into();
                    this.notify(NotificationType::Success, this.status.clone(), window, cx);
                }
                Ok(_) => this.fail("Unexpected log response", window, cx),
                Err(error) => this.fail(error.to_string(), window, cx),
            },
        );
    }

    pub(super) fn reset_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.save_preferences(Preferences::default(), window, cx);
    }

    pub(super) fn set_log_level(
        &mut self,
        level: Level,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.log_level == level {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.log_level = level;
        self.save_preferences(preferences, window, cx);
    }

    pub(super) fn set_record_logs(
        &mut self,
        record: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences.record_logs == record {
            return;
        }
        let mut preferences = self.preferences.clone();
        preferences.record_logs = record;
        self.save_preferences(preferences, window, cx);
    }
}

impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme: UiTheme = *active(cx);
        let view = cx.entity();
        let page = library_page(self, &view, window, &theme);
        let show_drop_target = self.dialog.is_none() && !self.busy();
        gpui::div()
            .size_full()
            .v_flex()
            .track_focus(&self.focus)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.import_dropped_paths(paths.paths().to_vec(), window, cx);
            }))
            .child(title_bar(self, &view, &theme))
            .child(
                gpui::div()
                    .v_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .bg(theme.color.canvas.hsla())
                    .child(
                        gpui::div()
                            .v_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .relative()
                            .child(page)
                            .when(show_drop_target, |this| this.child(drop_overlay(&theme))),
                    )
                    .when_some(
                        self.progress.clone().filter(|_| self.dialog.is_none()),
                        |this, progress| this.child(operation_bar(&progress, &theme)),
                    )
                    .child(status_bar(self, &theme)),
            )
    }
}

fn dialog_width(window: &Window, preferred: f32) -> f32 {
    (window.viewport_size().width.as_f32() - 64.0).clamp(480.0, preferred)
}

pub(super) fn palette_for(preference: ThemePreference) -> Theme {
    match preference {
        ThemePreference::CatppuccinMocha => Theme::CatppuccinMocha,
        ThemePreference::CatppuccinLatte => Theme::CatppuccinLatte,
        ThemePreference::NeutralDark => Theme::NeutralDark,
        ThemePreference::NeutralLight => Theme::NeutralLight,
        ThemePreference::GitHubDark => Theme::GitHubDark,
        ThemePreference::GitHubLight => Theme::GitHubLight,
    }
}

fn style_for(design_system: DesignSystem) -> Style {
    match design_system {
        DesignSystem::Fluent => Style::Fluent,
        DesignSystem::Base => Style::Base,
        DesignSystem::GitHub => Style::GitHub,
    }
}

fn title_bar(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let scan = view.clone();
    let add = view.clone();
    let settings = view.clone();
    TitleBar::new()
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(10.0))
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(28.0))
                        .rounded(px(theme.radius.control))
                        .bg(theme.color.accent_soft.hsla())
                        .child(
                            Icon::new(IconName::Gamepad2)
                                .size(px(16.0))
                                .text_color(theme.color.accent.hsla()),
                        ),
                )
                .child(
                    gpui::div()
                        .text_size(px(theme.text.body))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.color.text.hsla())
                        .child("GameManager"),
                )
                .child(gpui::div().flex_1())
                .child(
                    AppButton::new("title-scan")
                        .icon(IconName::FolderSearch)
                        .small()
                        .tooltip("Scan a folder")
                        .disabled(app.busy() || !app.loaded())
                        .on_click(move |_, window, cx| {
                            scan.update(cx, |this, cx| this.open_scan(window, cx));
                        }),
                )
                .child(
                    AppButton::new("title-add")
                        .label("Add")
                        .icon(IconName::Plus)
                        .primary()
                        .small()
                        .disabled(app.busy() || !app.loaded())
                        .on_click(move |_, window, cx| {
                            add.update(cx, |this, cx| this.open_editor(None, window, cx));
                        }),
                )
                .child(
                    AppButton::new("title-settings")
                        .icon(IconName::Settings2)
                        .small()
                        .tooltip("Settings")
                        .disabled(app.busy())
                        .on_click(move |_, window, cx| {
                            settings.update(cx, |this, cx| this.open_settings(window, cx));
                        }),
                ),
        )
        .into_any_element()
}

/// The drop affordance for platform file drags.
///
/// It stays mounted but hidden, so `drag_over` can reveal it from the typed
/// `ExternalPaths` payload. That avoids treating unrelated internal kit drags
/// as file drops. It deliberately has no mouse or click listeners, so it does
/// not close over library interactions.
fn drop_overlay(theme: &UiTheme) -> AnyElement {
    let backdrop = theme.color.canvas.hsla().alpha(0.88);
    gpui::div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .invisible()
        .drag_over::<ExternalPaths>(move |style, _, _, _| style.visible().bg(backdrop))
        .child(
            gpui::div()
                .v_flex()
                .items_center()
                .gap(px(theme.space.sm))
                .w(px(420.0))
                .p(px(theme.space.xl))
                .rounded(px(theme.radius.card))
                .border_2()
                .border_dashed()
                .border_color(theme.color.accent.hsla())
                .bg(theme.color.surface_raised.hsla())
                .shadow_lg()
                .child(
                    gpui::div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(56.0))
                        .rounded_full()
                        .bg(theme.color.accent_soft.hsla())
                        .child(
                            Icon::new(IconName::FolderDown)
                                .size(px(26.0))
                                .text_color(theme.color.accent.hsla()),
                        ),
                )
                .child(
                    gpui::div()
                        .text_size(px(theme.text.title))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.color.text.hsla())
                        .child("Drop to import"),
                )
                .child(
                    gpui::div()
                        .max_w(px(340.0))
                        .text_center()
                        .text_size(px(theme.text.label))
                        .line_height(px(19.0))
                        .text_color(theme.color.text_secondary.hsla())
                        .child(
                            "Game files and supported game folders are added directly. \
                             For a folder of games, use Scan.",
                        ),
                ),
        )
        .into_any_element()
}

/// One line that states exactly what a direct path import changed.
pub(super) fn import_paths_summary(added: usize, duplicates: usize, skipped: usize) -> String {
    let mut parts = Vec::new();
    if added > 0 {
        let noun = if added == 1 { "game" } else { "games" };
        parts.push(format!("Imported {added} {noun}"));
    } else {
        parts.push("No new games added".into());
    }
    if duplicates > 0 {
        parts.push(format!("{duplicates} already in your library"));
    }
    if skipped > 0 {
        parts.push(format!("{skipped} skipped"));
    }
    let mut summary = parts.join(" · ");
    if added == 0 && skipped > 0 {
        summary.push_str(". Use Scan for a folder of games.");
    }
    summary
}

pub(super) fn operation_bar(progress: &ProgressView, theme: &UiTheme) -> AnyElement {
    let percent = progress
        .fraction
        .map(|fraction| format!("{:.0}%", fraction * 100.0));
    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(6.0))
        .px(px(22.0))
        .py(px(10.0))
        .border_t_1()
        .border_color(theme.color.border_subtle.hsla())
        .bg(theme.color.surface_alt.hsla())
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    Icon::new(match progress.kind {
                        super::progress::ProgressKind::Download => IconName::Download,
                        super::progress::ProgressKind::Work => IconName::RefreshCw,
                    })
                    .size(px(15.0))
                    .text_color(theme.color.accent.hsla()),
                )
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(theme.text.label))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.color.text.hsla())
                        .child(progress.label.clone()),
                )
                .when_some(progress.detail.clone(), |this, detail| {
                    this.child(
                        gpui::div()
                            .text_size(px(theme.text.caption))
                            .text_color(theme.color.text_secondary.hsla())
                            .child(detail),
                    )
                })
                .when_some(percent, |this, percent| {
                    this.child(
                        gpui::div()
                            .text_size(px(theme.text.caption))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(theme.color.text_secondary.hsla())
                            .child(percent),
                    )
                }),
        )
        .child(
            progress_bar(
                "operation-progress",
                progress.label.clone(),
                progress
                    .fraction
                    .map_or(ProgressState::Indeterminate, ProgressState::Fraction),
            )
            .small()
            .color(theme.color.accent.hsla()),
        )
        .into_any_element()
}

fn status_bar(app: &Desktop, theme: &UiTheme) -> AnyElement {
    let count = format!("{} games", app.games.len());
    let has_progress = app.progress.is_some();
    let left = if has_progress {
        app.status.clone()
    } else {
        app.busy
            .clone()
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| app.status.clone())
    };
    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(10.0))
        .h(STATUS_BAR_HEIGHT)
        .px(px(22.0))
        .border_t_1()
        .border_color(theme.color.border_subtle.hsla())
        .bg(theme.color.status_bar.hsla())
        .text_size(px(theme.text.caption))
        .text_color(theme.color.text_tertiary.hsla())
        .child(if left.is_empty() && !has_progress {
            "Ready".to_owned()
        } else {
            left
        })
        .child(gpui::div().flex_1())
        .child(count)
        .into_any_element()
}
