//! Desktop state, background job handling, and the application shell.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::{App, AppControl, Bitmap, IconName, Tone, Ui, Waker};

use gamemanager_api::{
    ApiError, Context, DEFAULT_CARD_WIDTH, Event, LaunchExit, LibrarySort, Message,
    OperationProgress, ProfileSummary, RunnerKind, Snapshot,
};

use crate::chrome;
use crate::design::{NAV_BAR_HEIGHT, ROW_GAP, STATUS_BAR_HEIGHT, TOP_BAR_HEIGHT, WINDOW_MARGIN};
use crate::dialogs;
use crate::editor::{self, EditorForm, PathPick};
use crate::jobs::{self, Job, MessageJob};
use crate::launch::{
    LaunchFeedback, PendingLaunch, exit_feedback, launch_status, progress_text, waits_for_exit,
};
use crate::library;
use crate::scan::{self, ScanState};
use crate::settings;

#[cfg(test)]
use gamemanager_api::LaunchReport;

const VIEWS: [(View, &str); 2] = [(View::Library, "Library"), (View::Manage, "Manage")];
const SORTS: [(LibrarySort, &str); 3] = [
    (LibrarySort::Title, "Title"),
    (LibrarySort::Added, "Recent"),
    (LibrarySort::Runner, "Runner"),
];

/// Top-level pages, following the Bottles header switcher.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Library,
    Manage,
}

/// Management pages inside the second top-level view.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManageTab {
    Components,
    Python,
    Profiles,
    Maintenance,
    Settings,
}

/// Actions detected while drawing the top bars.
#[derive(Default)]
struct HeaderActions {
    add: bool,
    scan: bool,
    refresh: bool,
    preferences_changed: bool,
}

pub(crate) const MANAGE_TABS: [(ManageTab, &str); 5] = [
    (ManageTab::Components, "Components"),
    (ManageTab::Python, "Python"),
    (ManageTab::Profiles, "Profiles"),
    (ManageTab::Maintenance, "Maintenance"),
    (ManageTab::Settings, "Settings"),
];

/// The one window's presentation state.
pub(crate) struct GameManager {
    pub(crate) context: Arc<dyn Context>,
    pub(crate) tx: Sender<Job>,
    pub(crate) rx: Receiver<Job>,
    pub(crate) waker: Option<Waker>,
    pub(crate) snapshot: Option<Snapshot>,
    pub(crate) view: View,
    pub(crate) manage: ManageTab,
    pub(crate) search: String,
    pub(crate) sort: LibrarySort,
    pub(crate) card_width: u16,
    pub(crate) preferences_loaded: bool,
    pub(crate) busy: Option<String>,
    pub(crate) progress: Option<OperationProgress>,
    pub(crate) status: String,
    pub(crate) error: Option<String>,
    pub(crate) launch_feedback: Option<LaunchFeedback>,
    pub(crate) pending_launch: Option<PendingLaunch>,
    pub(crate) launch_generation: u64,
    /// An exit that arrived before its initial report, keyed by attempt.
    pub(crate) early_exits: HashMap<(u64, u64), Result<LaunchExit, ApiError>>,
    pub(crate) editor: Option<EditorForm>,
    pub(crate) close_editor: bool,
    pub(crate) remove_id: Option<u64>,
    pub(crate) file_pick: Option<PathPick>,
    pub(crate) covers: HashMap<u64, (PathBuf, Bitmap)>,
    pub(crate) cover_pending: HashMap<u64, PathBuf>,
    pub(crate) cover_active: usize,
    /// Card under the pointer last frame, for the hover actions overlay.
    pub(crate) hovered_game: Option<u64>,
    pub(crate) profiles: Option<Vec<ProfileSummary>>,
    pub(crate) profiles_loading: bool,
    pub(crate) profiles_error: Option<String>,
    pub(crate) remove_profile_id: Option<String>,
    pub(crate) remove_wine_prefix: Option<String>,
    pub(crate) remove_component: Option<gamemanager_api::Component>,
    pub(crate) wine_tool_prefix: Option<Option<String>>,
    pub(crate) new_prefix: String,
    pub(crate) new_prefix_error: Option<String>,
    pub(crate) drop_handled: bool,
    pub(crate) scan: Option<ScanState>,
    /// Fixed when the window opens; changing the preference needs a restart.
    pub(crate) custom_title_bar: bool,
}

impl GameManager {
    /// Builds the app around one application context.
    pub(crate) fn new(context: Arc<dyn Context>) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            context,
            tx,
            rx,
            waker: None,
            snapshot: None,
            view: View::Library,
            manage: ManageTab::Components,
            search: String::new(),
            sort: LibrarySort::Title,
            card_width: DEFAULT_CARD_WIDTH,
            preferences_loaded: false,
            busy: None,
            progress: None,
            status: String::new(),
            error: None,
            launch_feedback: None,
            pending_launch: None,
            launch_generation: 0,
            early_exits: HashMap::new(),
            editor: None,
            close_editor: false,
            remove_id: None,
            file_pick: None,
            covers: HashMap::new(),
            cover_pending: HashMap::new(),
            cover_active: 0,
            hovered_game: None,
            profiles: None,
            profiles_loading: false,
            profiles_error: None,
            remove_profile_id: None,
            remove_wine_prefix: None,
            remove_component: None,
            wine_tool_prefix: None,
            new_prefix: String::new(),
            new_prefix_error: None,
            drop_handled: false,
            scan: None,
            custom_title_bar: false,
        }
    }

    /// Builds the app with the snapshot and chrome choice read before the
    /// window opened.
    pub(crate) fn with_initial(
        context: Arc<dyn Context>,
        snapshot: Option<Snapshot>,
        custom_title_bar: bool,
    ) -> Self {
        let mut app = Self::new(context);
        app.custom_title_bar = custom_title_bar;
        if let Some(snapshot) = snapshot {
            app.sort = snapshot.preferences.sort;
            app.card_width = snapshot.preferences.card_width;
            app.preferences_loaded = true;
            app.snapshot = Some(snapshot);
        }
        app
    }

    fn drain_jobs(&mut self) {
        while let Ok(job) = self.rx.try_recv() {
            self.handle(job);
        }
    }

    fn handle(&mut self, job: Job) {
        match job {
            Job::Progress(progress) => self.progress = Some(progress),
            Job::Snapshot(result) => {
                self.busy = None;
                self.progress = None;
                match result {
                    Ok(snapshot) => {
                        if !self.preferences_loaded {
                            self.sort = snapshot.preferences.sort;
                            self.card_width = snapshot.preferences.card_width;
                            self.preferences_loaded = true;
                        }
                        let ids: std::collections::HashSet<u64> =
                            snapshot.games.iter().map(|game| game.id).collect();
                        self.covers.retain(|id, _| ids.contains(id));
                        self.cover_pending.retain(|id, _| ids.contains(id));
                        self.snapshot = Some(snapshot);
                        self.error = None;
                        self.schedule_covers();
                    }
                    Err(error) => self.error = Some(error.message),
                }
            }
            Job::Message(kind, result) => {
                self.busy = None;
                self.progress = None;
                self.handle_message(kind, result);
            }
            Job::Cover(id, path, bitmap) => {
                self.cover_active = self.cover_active.saturating_sub(1);
                if let Some(bitmap) = bitmap {
                    if self.cover_pending.get(&id) == Some(&path) {
                        self.cover_pending.remove(&id);
                    }
                    self.covers.insert(id, (path, bitmap));
                }
                // Keep a failed decode pending so it is not retried in a loop;
                // a later snapshot with a different path schedules a fresh read.
                self.schedule_covers();
            }
            Job::Launched {
                generation,
                id,
                title,
                runner,
                result,
            } => {
                if generation != self.launch_generation {
                    return;
                }
                self.busy = None;
                self.progress = None;
                match result {
                    Ok(report) => {
                        self.status = launch_status(&report, runner);
                        if waits_for_exit(&report.outcome) {
                            let log = report.log;
                            self.pending_launch = Some(PendingLaunch {
                                generation,
                                id,
                                log: log.clone(),
                            });
                            // An exit can arrive before this report reaches the UI.
                            if let Some(exit) = self.early_exits.remove(&(generation, id)) {
                                self.set_launch_exit(id, &title, runner, log, exit);
                            }
                        } else {
                            self.pending_launch = None;
                        }
                    }
                    Err(error) => {
                        self.pending_launch = None;
                        self.status = format!("Could not start {title}");
                        self.launch_feedback = Some(LaunchFeedback {
                            game_id: id,
                            heading: format!("Couldn't start {title}"),
                            message: error.message,
                            tone: Tone::Danger,
                            log: error.log,
                            missing_entry: error.missing_entry,
                        });
                    }
                }
            }
            Job::LaunchExit {
                generation,
                id,
                title,
                runner,
                result,
            } => {
                if let Some(pending) = self.pending_launch.take() {
                    if pending.generation != generation || pending.id != id {
                        self.pending_launch = Some(pending);
                    } else {
                        self.set_launch_exit(id, &title, runner, pending.log, result);
                        return;
                    }
                }
                if generation == self.launch_generation {
                    self.early_exits.insert((generation, id), result);
                }
            }
        }
    }

    fn handle_message(&mut self, kind: MessageJob, result: Result<Event, ApiError>) {
        match (kind, result) {
            (MessageJob::Saved, Ok(Event::GameSaved { id })) => {
                if self
                    .launch_feedback
                    .as_ref()
                    .is_some_and(|feedback| feedback.game_id == id)
                {
                    self.launch_feedback = None;
                }
                self.status = "Saved".into();
                self.close_editor = true;
                self.load_snapshot();
            }
            (MessageJob::Removed, Ok(Event::GameRemoved { .. })) => {
                self.status = "Removed from library".into();
                self.profiles = None;
                self.load_snapshot();
            }
            (MessageJob::Cleared, Ok(Event::LogCleared)) => {
                self.status = "Diagnostic log cleared".into();
            }
            (MessageJob::Preferences, Ok(Event::PreferencesSaved(preferences))) => {
                if let Some(snapshot) = self.snapshot.as_mut() {
                    snapshot.preferences = preferences;
                }
                self.status = "Preferences saved".into();
            }
            (MessageJob::Profiles, Ok(Event::ProfilesListed(profiles))) => {
                self.profiles = Some(profiles);
                self.profiles_loading = false;
                self.profiles_error = None;
                self.status = "Profiles loaded".into();
            }
            (MessageJob::Profiles, Ok(Event::OrphanProfileRemoved { profile_id })) => {
                self.status = format!("Deleted profile {profile_id}");
                self.profiles = None;
                self.profiles_loading = true;
                self.dispatch_message(
                    Message::ListProfiles,
                    MessageJob::Profiles,
                    "Reading profiles…",
                );
            }
            (MessageJob::Component, Ok(Event::ComponentChanged(_)))
            | (MessageJob::Python, Ok(Event::PythonInstalled(_)))
            | (MessageJob::WinePrefix, Ok(Event::WinePrepared(_)))
            | (MessageJob::WinePrefix, Ok(Event::WinePrefixPrepared(_))) => {
                self.status = "Component updated".into();
                self.load_snapshot();
            }
            (MessageJob::WinePrefix, Ok(Event::WinePrefixRemoved { id })) => {
                self.status = format!("Deleted Wine prefix {id}");
                self.load_snapshot();
            }
            (MessageJob::WineTool, Ok(Event::WineToolStarted)) => {
                self.status = "Wine tool started; startup not confirmed".into();
            }
            (MessageJob::PathsImported, Ok(Event::PathsImported { added, .. })) => {
                self.status = format!("Imported {added} games");
                self.load_snapshot();
            }
            (MessageJob::Scan, Ok(Event::Scanned(candidates))) => {
                if let Some(scan) = self.scan.as_mut() {
                    scan.selected = candidates
                        .iter()
                        .map(|candidate| !candidate.duplicate)
                        .collect();
                    scan.entry = vec![0; candidates.len()];
                    scan.candidates = candidates;
                    scan.scanned = true;
                    scan.scanning = false;
                    scan.error = None;
                }
                self.status = "Scan finished".into();
            }
            (MessageJob::Import, Ok(Event::Imported { count })) => {
                self.scan = None;
                self.status = format!("Imported {count} games");
                self.load_snapshot();
            }
            (_, Ok(_)) => self.status = "Unexpected application response".into(),
            (_, Err(error)) => {
                match kind {
                    MessageJob::Profiles => {
                        self.profiles_loading = false;
                        self.profiles_error = Some(error.message.clone());
                    }
                    MessageJob::Scan => {
                        if let Some(scan) = self.scan.as_mut() {
                            scan.scanning = false;
                            scan.error = Some(error.message.clone());
                        }
                    }
                    MessageJob::Import => {
                        if let Some(scan) = self.scan.as_mut() {
                            scan.error = Some(error.message.clone());
                        }
                    }
                    _ => {}
                }
                self.status = format!("Could not complete: {}", error.message)
            }
        }
    }

    fn set_launch_exit(
        &mut self,
        id: u64,
        title: &str,
        runner: RunnerKind,
        log: Option<PathBuf>,
        result: Result<LaunchExit, ApiError>,
    ) {
        if let Some((feedback, status)) = exit_feedback(id, title, runner, log, result) {
            if let Some(feedback) = feedback {
                self.launch_feedback = Some(feedback);
            }
            if let Some(status) = status {
                self.status = status;
            }
        }
    }

    pub(crate) fn load_snapshot(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.busy = Some("Loading library…".into());
        self.progress = None;
        self.error = None;
        jobs::load_snapshot(self.context.clone(), self.tx.clone(), waker);
    }

    /// Persists the library presentation preferences.
    pub(crate) fn save_preferences(&mut self) {
        if self.busy.is_some() {
            return;
        }
        let Some(mut preferences) = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.preferences.clone())
        else {
            return;
        };
        preferences.sort = self.sort;
        preferences.card_width = self.card_width;
        self.dispatch_message(
            Message::SavePreferences(preferences),
            MessageJob::Preferences,
            "Saving preferences…",
        );
    }

    pub(crate) fn dispatch_message(
        &mut self,
        message: Message,
        job: MessageJob,
        label: &str,
    ) -> bool {
        if self.busy.is_some() {
            return false;
        }
        let Some(waker) = self.waker.clone() else {
            return false;
        };
        self.busy = Some(label.into());
        self.progress = None;
        self.error = None;
        jobs::dispatch(self.context.clone(), self.tx.clone(), waker, message, job);
        true
    }

    pub(crate) fn start_launch(&mut self, id: u64) {
        if self.busy.is_some() {
            return;
        }
        let Some(game) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.games.iter().find(|game| game.id == id))
            .cloned()
        else {
            self.status = "That game is no longer in the library.".into();
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.busy = Some(format!("Starting {}…", game.title));
        self.status = format!("Starting {}…", game.title);
        self.progress = None;
        self.launch_feedback = None;
        self.pending_launch = None;
        self.early_exits.clear();
        self.launch_generation = self.launch_generation.wrapping_add(1);
        let generation = self.launch_generation;
        jobs::launch(
            self.context.clone(),
            self.tx.clone(),
            waker,
            generation,
            game.id,
            game.title,
            game.runner,
        );
    }

    pub(crate) fn save_editor(&mut self, form: EditorForm) {
        if self.busy.is_some() {
            self.editor = Some(form);
            return;
        }
        let draft = form.draft();
        let message = match form.id {
            Some(id) => Message::UpdateGame { id, draft },
            None => Message::AddGame(draft),
        };
        self.editor = Some(form);
        self.dispatch_message(message, MessageJob::Saved, "Saving…");
    }

    pub(crate) fn open_editor(&mut self, ui: &mut Ui<'_>, id: Option<u64>) {
        if self.busy.is_some() {
            return;
        }
        let form = match id {
            Some(id) => {
                let Some(game) = self
                    .snapshot
                    .as_ref()
                    .and_then(|snapshot| snapshot.games.iter().find(|game| game.id == id))
                    .cloned()
                else {
                    self.status = "That game is no longer in the library.".into();
                    return;
                };
                EditorForm::from_game(&game)
            }
            None => EditorForm::new(),
        };
        self.editor = Some(form);
        ui.open_dialog("editor");
    }

    pub(crate) fn open_scan(&mut self, ui: &mut Ui<'_>) {
        if self.busy.is_some() || self.scan.is_some() {
            return;
        }
        let options = self
            .snapshot
            .as_ref()
            .map(|snapshot| snapshot.preferences.scan.clone())
            .unwrap_or_default();
        self.scan = Some(ScanState::new(options));
        ui.open_dialog("scan");
    }

    pub(crate) fn reveal_launch_log(&mut self, id: u64, ui: &mut Ui<'_>) {
        let path = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.games.iter().find(|game| game.id == id))
            .map(|game| game.profile.join("launch.log"));
        match path {
            Some(path) if path.is_file() => {
                if std::process::Command::new("xdg-open")
                    .arg(&path)
                    .spawn()
                    .is_err()
                {
                    ui.toast("Could not open the launch log").danger();
                }
            }
            _ => {
                ui.toast("No launch log has been recorded for this game.")
                    .primary();
            }
        }
    }

    pub(crate) fn remove_game(&mut self, id: u64) {
        if self.dispatch_message(Message::RemoveGame { id }, MessageJob::Removed, "Removing…") {
            self.remove_id = None;
        }
    }

    fn schedule_covers(&mut self) {
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let pending: Vec<(u64, PathBuf)> = snapshot
            .games
            .iter()
            .filter_map(|game| {
                let path = game.cover_image.clone()?;
                if self
                    .covers
                    .get(&game.id)
                    .is_some_and(|(current, _)| current == &path)
                    || self.cover_pending.get(&game.id) == Some(&path)
                {
                    return None;
                }
                Some((game.id, path))
            })
            .collect();
        for (id, path) in pending {
            if self.cover_active >= 4 {
                break;
            }
            self.cover_active += 1;
            self.cover_pending.insert(id, path.clone());
            jobs::load_cover(id, path, self.tx.clone(), waker.clone());
        }
    }

    fn header(&mut self, ui: &mut Ui<'_>) -> HeaderActions {
        let busy = self.busy.is_some();
        let library = self.view == View::Library;
        let custom_title_bar = self.custom_title_bar;
        let theme = ui.theme();
        let mut actions = HeaderActions::default();
        ui.row()
            .w_fill()
            .h(TOP_BAR_HEIGHT)
            .items_center()
            .gap(ROW_GAP)
            .px(WINDOW_MARGIN)
            .bg(theme.background)
            .when(custom_title_bar, |row| row.drag_window())
            .children(|ui| {
                ui.segmented(&mut self.view)
                    .small()
                    .aria_label("Section")
                    .children(|group| {
                        for (view, label) in VIEWS {
                            group.item(view, label);
                        }
                    });
                ui.spacer();
                if library {
                    if ui
                        .button("Add game")
                        .icon(IconName::Plus)
                        .primary()
                        .small()
                        .disabled(busy)
                        .clicked()
                    {
                        actions.add = true;
                    }
                    if ui
                        .button("Scan")
                        .icon(IconName::Folder)
                        .outline()
                        .small()
                        .disabled(busy)
                        .clicked()
                    {
                        actions.scan = true;
                    }
                }
                if ui
                    .button("Refresh")
                    .icon(IconName::Refresh)
                    .ghost()
                    .small()
                    .icon_only()
                    .tooltip("Refresh")
                    .disabled(busy)
                    .clicked()
                {
                    actions.refresh = true;
                }
                if custom_title_bar {
                    ui.container(cpui::Style::default().w(1).h(20).bg(theme.border));
                    chrome::window_controls(ui);
                }
            });
        ui.row()
            .w_fill()
            .h(NAV_BAR_HEIGHT)
            .items_center()
            .gap(ROW_GAP)
            .px(WINDOW_MARGIN)
            .children(|ui| {
                if library {
                    ui.text_input(&mut self.search)
                        .icon(IconName::Search)
                        .placeholder("Search games")
                        .w(280);
                    ui.spacer();
                    ui.text("Sort").text_sm().muted();
                    if ui
                        .select(&mut self.sort, &SORTS)
                        .w(140)
                        .disabled(busy)
                        .changed()
                    {
                        actions.preferences_changed = true;
                    }
                } else {
                    ui.tabs(&mut self.manage, &MANAGE_TABS).line();
                }
            });
        actions
    }

    fn status_bar(&mut self, ui: &mut Ui<'_>) {
        let status = if let Some(progress) = self.progress {
            progress_text(progress)
        } else if let Some(busy) = &self.busy {
            busy.clone()
        } else {
            self.status.clone()
        };
        let count = self
            .snapshot
            .as_ref()
            .map_or(0, |snapshot| snapshot.games.len());
        let muted = ui.theme().muted;
        ui.row()
            .w_fill()
            .h(STATUS_BAR_HEIGHT)
            .items_center()
            .gap(6)
            .px(WINDOW_MARGIN)
            .bg(muted)
            .children(|ui| {
                if self.busy.is_some() {
                    ui.spinner();
                }
                if status.is_empty() {
                    ui.text("Ready").text_sm().muted().w_fill();
                } else {
                    ui.text(status).text_sm().muted().truncate().w_fill();
                }
                ui.text(format!("{count} games")).text_sm().muted();
            });
    }

    fn shell(&mut self, ui: &mut Ui<'_>) {
        let actions = self.header(ui);
        dialogs::feedback_card(self, ui);
        ui.column()
            .w_fill()
            .h_fill()
            .children(|ui| match self.view {
                View::Library => library::library(self, ui),
                View::Manage => settings::manage(self, ui),
            });
        self.status_bar(ui);
        if actions.add {
            self.open_editor(ui, None);
        }
        if actions.scan {
            self.open_scan(ui);
        }
        if actions.preferences_changed {
            self.save_preferences();
        }
        if actions.refresh {
            self.load_snapshot();
        }
    }
}

impl App for GameManager {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.waker.is_none() {
            self.waker = Some(app.waker());
            if self.snapshot.is_some() {
                self.schedule_covers();
            } else {
                self.load_snapshot();
            }
        }
        self.drain_jobs();
        self.drop_handled = false;
        if app.windows().is_empty() {
            app.quit();
        }
    }

    fn ui(&mut self, ui: &mut Ui<'_>) {
        if self.close_editor {
            ui.close_dialog("editor");
            self.editor = None;
            self.close_editor = false;
        } else if self.editor.is_some() && !ui.is_dialog_open("editor") {
            self.editor = None;
        }

        self.shell(ui);
        if !self.drop_handled && !ui.dropped_files().is_empty() && self.busy.is_none() {
            self.drop_handled = true;
            let paths = ui.dropped_files().to_vec();
            self.dispatch_message(
                Message::ImportPaths(paths),
                MessageJob::PathsImported,
                "Importing dropped items…",
            );
        }
        editor::editor_dialog(self, ui);
        scan::scan_dialog(self, ui);
        dialogs::remove_dialog(self, ui);
        dialogs::remove_profile_dialog(self, ui);
        dialogs::remove_wine_prefix_dialog(self, ui);
        dialogs::remove_component_dialog(self, ui);
    }
}

#[cfg(test)]
mod render_tests {
    use super::*;
    use gamemanager_api::{
        Component, ComponentSummary, PythonSummary, WinePrefixSummary, WineSummary,
    };
    use std::path::PathBuf;

    struct UnusedContext;

    impl Context for UnusedContext {
        fn dispatch(&self, _: Message) -> Result<Event, ApiError> {
            Err(ApiError::new("unused"))
        }

        fn launch(
            &self,
            _: u64,
            _: Option<gamemanager_api::LaunchExitCallback>,
        ) -> Result<LaunchReport, gamemanager_api::LaunchError> {
            Err(gamemanager_api::LaunchError::from(ApiError::new("unused")))
        }
    }

    fn game(id: u64, title: &str, runner: RunnerKind) -> gamemanager_api::GameSummary {
        gamemanager_api::GameSummary {
            id,
            title: title.into(),
            root: PathBuf::from("/games/Example"),
            entry: PathBuf::from("/games/Example/game.sh"),
            runner,
            command: None,
            arguments: Vec::new(),
            cover: None,
            cover_image: None,
            profile_id: format!("00000000-0000-4000-8000-{id:012}"),
            profile: PathBuf::from(format!("/data/profiles/{id}")),
            needs_setup: false,
            wine_prefix: None,
        }
    }

    pub(super) fn snapshot() -> Snapshot {
        let mut needs_setup = game(3, "Needs Setup", RunnerKind::Umu);
        needs_setup.needs_setup = true;
        Snapshot {
            games: vec![
                game(1, "Example", RunnerKind::Native),
                game(2, "Windows Game", RunnerKind::Umu),
                needs_setup,
            ],
            components: vec![ComponentSummary {
                component: Component::Nwjs,
                version: Some("0.99.0".into()),
                error: None,
                directory: PathBuf::from("/data/runtimes/nwjs"),
            }],
            wine: WineSummary {
                directory: PathBuf::from("/data/runtimes/umu/wine"),
                ready: true,
            },
            wine_list: vec![WinePrefixSummary {
                id: "adventure".into(),
                directory: PathBuf::from("/data/wine-prefixes/adventure"),
                ready: true,
            }],
            python: PythonSummary {
                directory: PathBuf::from("/data/runtimes/python"),
                interpreter: PathBuf::from("/data/runtimes/python/bin/python"),
                version: "3.14".into(),
                uv_version: "0.13".into(),
                ready: true,
            },
            preferences: gamemanager_api::Preferences::default(),
            data_root: PathBuf::from("/data"),
            log_path: PathBuf::from("/data/logs/gamemanager.log"),
        }
    }

    fn render(mut app: GameManager) -> (cpui::Offscreen, cpui::Context) {
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        (target, context)
    }

    fn write_ppm(target: &cpui::Offscreen, path: &str) {
        let snapshot = target.snapshot();
        let mut ppm = format!("P6\n{} {}\n255\n", snapshot.width, snapshot.height).into_bytes();
        for pixel in &snapshot.pixels {
            ppm.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]);
        }
        std::fs::write(path, ppm).unwrap();
    }

    #[test]
    fn library_cards_render_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(snapshot());
        app.covers.insert(
            1,
            (
                PathBuf::from("/games/Example/cover.png"),
                Bitmap::from_rgba(480, 640, vec![0x33; 480 * 640 * 4]).unwrap(),
            ),
        );
        let (target, _) = render(app);
        if let Ok(path) = std::env::var("CPUI_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    struct WithHover(GameManager, u64);

    impl App for WithHover {
        fn update(&mut self, app: &mut AppControl<'_>) {
            self.0.update(app);
        }

        fn ui(&mut self, ui: &mut Ui<'_>) {
            self.0.hovered_game = Some(self.1);
            self.0.ui(ui);
        }
    }

    #[test]
    fn library_card_widths_render_offscreen() {
        for (width, variable) in [
            (gamemanager_api::MIN_CARD_WIDTH, "CPUI_SMALL_SNAPSHOT"),
            (gamemanager_api::MAX_CARD_WIDTH, "CPUI_LARGE_SNAPSHOT"),
        ] {
            let mut app = GameManager::new(Arc::new(UnusedContext));
            app.snapshot = Some(snapshot());
            app.card_width = width;
            let (target, _) = render(app);
            if let Ok(path) = std::env::var(variable) {
                write_ppm(&target, &path);
            }
        }
    }

    #[test]
    fn library_hover_actions_render_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(snapshot());
        let mut app = WithHover(app, 1);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        context.frame(&mut target, &mut app);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_HOVER_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn custom_title_bar_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(snapshot());
        app.custom_title_bar = true;
        let (target, _) = render(app);
        if let Ok(path) = std::env::var("CPUI_CHROME_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn manage_components_render_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Components;
        let (target, _) = render(app);
        if let Ok(path) = std::env::var("CPUI_MANAGE_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }
}

#[cfg(test)]
mod page_render_tests {
    use super::*;
    use crate::scan::ScanState;
    use gamemanager_api::{ProfileSummary, ScanOptions};
    use std::path::PathBuf;

    struct UnusedContext;

    impl Context for UnusedContext {
        fn dispatch(&self, _: Message) -> Result<Event, ApiError> {
            Err(ApiError::new("unused"))
        }

        fn launch(
            &self,
            _: u64,
            _: Option<gamemanager_api::LaunchExitCallback>,
        ) -> Result<LaunchReport, gamemanager_api::LaunchError> {
            Err(gamemanager_api::LaunchError::from(ApiError::new("unused")))
        }
    }

    struct WithScan(GameManager);

    impl App for WithScan {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.open_dialog("scan");
            self.0.ui(ui);
        }
    }

    fn write_ppm(target: &cpui::Offscreen, path: &str) {
        let snapshot = target.snapshot();
        let mut ppm = format!("P6\n{} {}\n255\n", snapshot.width, snapshot.height).into_bytes();
        for pixel in &snapshot.pixels {
            ppm.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]);
        }
        std::fs::write(path, ppm).unwrap();
    }

    #[test]
    fn scan_dialog_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.scan = Some(ScanState::new(ScanOptions::default()));
        let mut app = WithScan(app);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_SCAN_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn settings_page_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Settings;
        app.custom_title_bar = true;
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_SETTINGS_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    struct WithEditor(GameManager);

    impl App for WithEditor {
        fn update(&mut self, app: &mut AppControl<'_>) {
            self.0.update(app);
        }

        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.open_dialog("editor");
            self.0.ui(ui);
        }
    }

    #[test]
    fn editor_with_profile_actions_renders_offscreen() {
        let snapshot = super::render_tests::snapshot();
        let game = snapshot.games[0].clone();
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(snapshot);
        app.editor = Some(EditorForm::from_game(&game));
        let mut app = WithEditor(app);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_EDITOR_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn python_page_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Python;
        app.custom_title_bar = true;
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_PYTHON_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn maintenance_page_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Maintenance;
        app.custom_title_bar = true;
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_MAINTENANCE_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }

    #[test]
    fn profiles_page_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Profiles;
        app.profiles = Some(vec![ProfileSummary {
            profile_id: "00000000-0000-4000-8000-000000000007".into(),
            game_id: None,
            directory: PathBuf::from("/data/profiles/00000000-0000-4000-8000-000000000007"),
            game_title: None,
            bytes: Some(4096),
            exists: true,
        }]);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        context.frame(&mut target, &mut app);
        if let Ok(path) = std::env::var("CPUI_PROFILES_SNAPSHOT") {
            write_ppm(&target, &path);
        }
    }
}

#[cfg(test)]
mod state_tests {
    use super::*;

    struct UnusedContext;

    impl Context for UnusedContext {
        fn dispatch(&self, _: Message) -> Result<Event, ApiError> {
            Err(ApiError::new("unused"))
        }

        fn launch(
            &self,
            _: u64,
            _: Option<gamemanager_api::LaunchExitCallback>,
        ) -> Result<LaunchReport, gamemanager_api::LaunchError> {
            Err(gamemanager_api::LaunchError::from(ApiError::new("unused")))
        }
    }

    #[test]
    fn the_initial_snapshot_prefills_sort_and_chrome() {
        let mut snapshot = super::render_tests::snapshot();
        snapshot.preferences.sort = LibrarySort::Runner;
        let card_width = snapshot.preferences.card_width;
        let app = GameManager::with_initial(Arc::new(UnusedContext), Some(snapshot), true);
        assert!(app.custom_title_bar);
        assert!(app.preferences_loaded);
        assert_eq!(app.sort, LibrarySort::Runner);
        assert_eq!(app.card_width, card_width);
        assert!(app.snapshot.is_some());
    }

    #[test]
    fn an_exit_before_the_initial_report_is_replayed() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.launch_generation = 1;
        app.handle(Job::LaunchExit {
            generation: 1,
            id: 7,
            title: "Example".into(),
            runner: RunnerKind::Native,
            result: Ok(LaunchExit {
                success: false,
                status: "exit code 9".into(),
            }),
        });
        assert!(app.launch_feedback.is_none());
        app.handle(Job::Launched {
            generation: 1,
            id: 7,
            title: "Example".into(),
            runner: RunnerKind::Native,
            result: Ok(LaunchReport {
                title: "Example".into(),
                outcome: gamemanager_api::LaunchOutcome::Started,
                log: None,
            }),
        });
        let feedback = app.launch_feedback.expect("stored exit is applied");
        assert_eq!(feedback.game_id, 7);
        assert!(feedback.message.contains("exit code 9"));
    }

    #[test]
    fn a_failed_cover_decode_stays_pending_without_a_second_job() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        let path = PathBuf::from("/games/Example/cover.png");
        app.cover_pending.insert(7, path.clone());
        app.cover_active = 1;
        app.waker = Some(Waker::new(|| {}));
        app.snapshot = Some(super::render_tests::snapshot());
        app.handle(Job::Cover(7, path.clone(), None));
        assert_eq!(app.cover_active, 0);
        assert_eq!(app.cover_pending.get(&7), Some(&path));
        assert!(app.rx.try_recv().is_err());
    }

    #[test]
    fn an_exit_from_an_older_attempt_is_dropped() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.launch_generation = 2;
        app.handle(Job::LaunchExit {
            generation: 1,
            id: 7,
            title: "Old".into(),
            runner: RunnerKind::Native,
            result: Ok(LaunchExit {
                success: false,
                status: "exit code 9".into(),
            }),
        });
        assert!(app.early_exits.is_empty());
        assert!(app.launch_feedback.is_none());
    }
}
