//! Desktop state, background job handling, and the application shell.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::{App, AppControl, Bitmap, IconName, Tone, Ui, Waker};

use gamemanager_api::{
    ApiError, Context, Event, LaunchExit, LaunchOutcome, LaunchReport, LibrarySort, Message,
    OperationProgress, ProfileSummary, RunnerKind, Snapshot,
};

use crate::editor::{self, EditorForm, PathPick};
use crate::jobs::{self, Job, MessageJob};
use crate::library;
use crate::scan::{self, ScanState};
use crate::settings;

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

pub(crate) const MANAGE_TABS: [(ManageTab, &str); 5] = [
    (ManageTab::Components, "Components"),
    (ManageTab::Python, "Python"),
    (ManageTab::Profiles, "Profiles"),
    (ManageTab::Maintenance, "Maintenance"),
    (ManageTab::Settings, "Settings"),
];

/// A surviving launch that may still report its final exit.
pub(crate) struct PendingLaunch {
    pub(crate) generation: u64,
    pub(crate) id: u64,
    pub(crate) log: Option<PathBuf>,
}

/// One actionable launch message shown above the library.
#[derive(Clone)]
pub(crate) struct LaunchFeedback {
    pub(crate) game_id: u64,
    pub(crate) heading: String,
    pub(crate) message: String,
    pub(crate) tone: Tone,
    pub(crate) log: Option<PathBuf>,
    pub(crate) missing_entry: Option<PathBuf>,
}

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
    pub(crate) covers: HashMap<u64, Bitmap>,
    pub(crate) cover_pending: HashMap<u64, PathBuf>,
    pub(crate) profiles: Option<Vec<ProfileSummary>>,
    pub(crate) profiles_loading: bool,
    pub(crate) profiles_error: Option<String>,
    pub(crate) remove_profile_id: Option<u64>,
    pub(crate) remove_wine_prefix: Option<String>,
    pub(crate) wine_tool_prefix: Option<Option<String>>,
    pub(crate) new_prefix: String,
    pub(crate) new_prefix_error: Option<String>,
    pub(crate) drop_handled: bool,
    pub(crate) scan: Option<ScanState>,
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
            profiles: None,
            profiles_loading: false,
            profiles_error: None,
            remove_profile_id: None,
            remove_wine_prefix: None,
            wine_tool_prefix: None,
            new_prefix: String::new(),
            new_prefix_error: None,
            drop_handled: false,
            scan: None,
        }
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
                        self.sort = snapshot.preferences.sort;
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
            Job::Cover(id, bitmap) => {
                self.cover_pending.remove(&id);
                if let Some(bitmap) = bitmap {
                    self.covers.insert(id, bitmap);
                }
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
            (MessageJob::Profiles, Ok(Event::OrphanProfileRemoved { id })) => {
                self.status = format!("Deleted profile {id}");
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
        match result {
            Ok(exit) if !exit.success => {
                let message = format!(
                    "{}: {} exited with {}.",
                    title,
                    runner_actor(runner),
                    exit.status
                );
                self.launch_feedback = Some(LaunchFeedback {
                    game_id: id,
                    heading: "Launch process failed".into(),
                    message,
                    tone: Tone::Danger,
                    log,
                    missing_entry: None,
                });
            }
            Ok(_) => {
                if runner == RunnerKind::Umu {
                    self.status = format!("UMU session ended for {title}");
                }
            }
            Err(error) => {
                self.launch_feedback = Some(LaunchFeedback {
                    game_id: id,
                    heading: "Launch status unclear".into(),
                    message: format!(
                        "Could not determine the launch exit status for {title}: {}",
                        error.message
                    ),
                    tone: Tone::Warning,
                    log,
                    missing_entry: None,
                });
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

    pub(crate) fn dispatch_message(&mut self, message: Message, job: MessageJob, label: &str) {
        if self.busy.is_some() {
            return;
        }
        let Some(waker) = self.waker.clone() else {
            return;
        };
        self.busy = Some(label.into());
        self.progress = None;
        self.error = None;
        jobs::dispatch(self.context.clone(), self.tx.clone(), waker, message, job);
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

    pub(crate) fn remove_game(&mut self, id: u64) {
        self.remove_id = None;
        self.dispatch_message(Message::RemoveGame { id }, MessageJob::Removed, "Removing…");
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
            .filter(|game| {
                !self.covers.contains_key(&game.id) && !self.cover_pending.contains_key(&game.id)
            })
            .filter_map(|game| Some((game.id, game.cover_image.clone()?)))
            .collect();
        for (id, path) in pending {
            self.cover_pending.insert(id, path.clone());
            jobs::load_cover(id, path, self.tx.clone(), waker.clone());
        }
    }

    fn header(&mut self, ui: &mut Ui<'_>) -> (bool, bool, bool) {
        let busy = self.busy.is_some();
        let mut add = false;
        let mut scan = false;
        let mut refresh = false;
        ui.row()
            .w_fill()
            .items_center()
            .gap(10)
            .px(16)
            .py(10)
            .children(|ui| {
                ui.title("GameManager");
                ui.spacer();
                if ui
                    .button("Add game")
                    .icon(IconName::Plus)
                    .primary()
                    .disabled(busy)
                    .clicked()
                {
                    add = true;
                }
                if ui
                    .button("Scan")
                    .icon(IconName::Folder)
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    scan = true;
                }
                if ui
                    .button("Refresh")
                    .icon(IconName::Refresh)
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    refresh = true;
                }
            });
        ui.row()
            .w_fill()
            .items_center()
            .gap(8)
            .px(16)
            .children(|ui| {
                ui.tabs(&mut self.view, &VIEWS).line();
                ui.spacer();
                ui.text_input(&mut self.search)
                    .icon(IconName::Search)
                    .placeholder("Search games")
                    .w(260);
                ui.select(&mut self.sort, &SORTS).w(140);
            });
        (add, scan, refresh)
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
            .items_center()
            .gap(8)
            .px(16)
            .py(6)
            .bg(muted)
            .children(|ui| {
                if status.is_empty() {
                    ui.text("Ready").text_sm().muted().w_fill();
                } else {
                    ui.text(status).text_sm().muted().truncate().w_fill();
                }
                ui.text(format!("{count} games")).text_sm().muted();
            });
    }

    fn feedback_card(&mut self, ui: &mut Ui<'_>) {
        let Some(feedback) = self.launch_feedback.clone() else {
            return;
        };
        let mut dismiss = false;
        let mut locate = false;
        let mut open_log = None;
        ui.card().children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(&feedback.heading)
                    .font_semibold()
                    .truncate()
                    .w_fill();
                if ui.button("Dismiss").ghost().small().clicked() {
                    dismiss = true;
                }
            });
            ui.alert(&feedback.message).tone(feedback.tone);
            ui.row().w_fill().gap(8).children(|ui| {
                if let Some(log) = &feedback.log
                    && ui
                        .button("Open launch log")
                        .icon(IconName::FileText)
                        .outline()
                        .small()
                        .clicked()
                {
                    open_log = Some(log.clone());
                }
                if feedback.missing_entry.is_some()
                    && ui
                        .button("Locate entry…")
                        .icon(IconName::FolderOpen)
                        .primary()
                        .small()
                        .clicked()
                {
                    locate = true;
                }
            });
        });
        if let Some(path) = open_log
            && std::process::Command::new("xdg-open")
                .arg(&path)
                .spawn()
                .is_err()
        {
            ui.toast("Could not open the launch log").danger();
        }
        if dismiss {
            self.launch_feedback = None;
        }
        if locate {
            let Some(game) = self
                .snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .games
                        .iter()
                        .find(|game| game.id == feedback.game_id)
                })
                .cloned()
            else {
                self.launch_feedback = None;
                self.status = "That game is no longer in the library.".into();
                return;
            };
            let mut form = EditorForm::from_game(&game);
            form.recovery_missing = feedback.missing_entry.clone();
            self.editor = Some(form);
            self.launch_feedback = None;
            ui.open_dialog("editor");
        }
    }

    fn remove_dialog(&mut self, ui: &mut Ui<'_>) {
        let Some(id) = self.remove_id else {
            return;
        };
        let Some(title) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.games.iter().find(|game| game.id == id))
            .map(|game| game.title.clone())
        else {
            self.remove_id = None;
            return;
        };
        if !ui.is_dialog_open("remove") {
            ui.open_dialog("remove");
        }
        let confirmed = ui
            .alert_dialog("remove", format!("Remove {title}?"))
            .description("The library entry is removed. Game files, profiles, and saves stay.")
            .confirm("Remove")
            .danger()
            .confirmed();
        if confirmed {
            self.remove_game(id);
        } else if !ui.is_dialog_open("remove") {
            self.remove_id = None;
        }
    }

    fn remove_wine_prefix_dialog(&mut self, ui: &mut Ui<'_>) {
        let Some(id) = self.remove_wine_prefix.clone() else {
            return;
        };
        if !ui.is_dialog_open("remove-wine-prefix") {
            ui.open_dialog("remove-wine-prefix");
        }
        let confirmed = ui
            .alert_dialog("remove-wine-prefix", format!("Delete Wine prefix {id}?"))
            .description(
                "This permanently removes the prefix registry, drive_c, and saves inside it.                  Close games and Wine tools using it first.",
            )
            .confirm("Delete prefix")
            .danger()
            .confirmed();
        if confirmed {
            self.remove_wine_prefix = None;
            self.dispatch_message(
                Message::RemoveWinePrefix { id },
                MessageJob::WinePrefix,
                "Deleting Wine prefix…",
            );
        } else if !ui.is_dialog_open("remove-wine-prefix") {
            self.remove_wine_prefix = None;
        }
    }

    fn remove_profile_dialog(&mut self, ui: &mut Ui<'_>) {
        let Some(id) = self.remove_profile_id else {
            return;
        };
        if !ui.is_dialog_open("remove-profile") {
            ui.open_dialog("remove-profile");
        }
        let confirmed = ui
            .alert_dialog("remove-profile", format!("Delete profile {id}?"))
            .description("This permanently removes the profile folder and every save inside it.")
            .confirm("Delete profile")
            .danger()
            .confirmed();
        if confirmed {
            self.remove_profile_id = None;
            self.dispatch_message(
                Message::RemoveOrphanProfile { id },
                MessageJob::Profiles,
                "Deleting profile…",
            );
        } else if !ui.is_dialog_open("remove-profile") {
            self.remove_profile_id = None;
        }
    }

    fn shell(&mut self, ui: &mut Ui<'_>) {
        let (add, scan, refresh) = self.header(ui);
        self.feedback_card(ui);
        ui.column()
            .w_fill()
            .h_fill()
            .children(|ui| match self.view {
                View::Library => library::library(self, ui),
                View::Manage => settings::manage(self, ui),
            });
        self.status_bar(ui);
        if add {
            self.open_editor(ui, None);
        }
        if scan {
            self.open_scan(ui);
        }
        if refresh {
            self.load_snapshot();
        }
    }
}

impl App for GameManager {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.waker.is_none() {
            self.waker = Some(app.waker());
            self.load_snapshot();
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
        self.remove_dialog(ui);
        self.remove_profile_dialog(ui);
        self.remove_wine_prefix_dialog(ui);
    }
}

/// What the startup observation did and did not confirm. `Started` is a
/// running process, not an observed game window.
pub(crate) fn launch_status(report: &LaunchReport, runner: RunnerKind) -> String {
    match &report.outcome {
        LaunchOutcome::Started => {
            format!("Process started for {}; window not confirmed", report.title)
        }
        LaunchOutcome::HandedOff => {
            let launcher = if runner == RunnerKind::Umu {
                "UMU"
            } else {
                "Launcher"
            };
            format!(
                "{launcher} started for {}; game startup not confirmed",
                report.title
            )
        }
        LaunchOutcome::Exited { status } => {
            format!("{} exited during startup ({status})", report.title)
        }
        LaunchOutcome::Unconfirmed => format!(
            "Process started for {}; startup could not be confirmed",
            report.title
        ),
    }
}

/// Only a surviving process can report a later exit.
pub(crate) fn waits_for_exit(outcome: &LaunchOutcome) -> bool {
    !matches!(outcome, LaunchOutcome::Exited { .. })
}

pub(crate) fn runner_actor(runner: RunnerKind) -> &'static str {
    match runner {
        RunnerKind::Native => "The game",
        RunnerKind::Nwjs => "NW.js",
        RunnerKind::Umu => "UMU",
        RunnerKind::External => "The custom command",
    }
}

pub(crate) fn progress_text(progress: OperationProgress) -> String {
    match progress {
        OperationProgress::Downloading {
            artifact,
            downloaded,
            total: Some(total),
        } if total > 0 => format!(
            "Downloading {artifact}: {:.0}%",
            downloaded as f32 / total as f32 * 100.0
        ),
        OperationProgress::Downloading { artifact, .. } => {
            format!("Downloading {artifact}")
        }
        OperationProgress::Working { label } => label.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: LaunchOutcome) -> LaunchReport {
        LaunchReport {
            title: "Example".into(),
            outcome,
            log: None,
        }
    }

    #[test]
    fn started_describes_a_process_not_a_window() {
        let status = launch_status(&report(LaunchOutcome::Started), RunnerKind::Native);
        assert!(status.contains("window not confirmed"));
        assert!(!status.to_lowercase().contains("window opened"));
    }

    #[test]
    fn handed_off_does_not_claim_the_game_started() {
        let status = launch_status(&report(LaunchOutcome::HandedOff), RunnerKind::Umu);
        assert!(status.contains("UMU started"));
        assert!(status.contains("game startup not confirmed"));
    }

    #[test]
    fn only_surviving_outcomes_wait_for_the_callback() {
        for outcome in [
            LaunchOutcome::Started,
            LaunchOutcome::HandedOff,
            LaunchOutcome::Unconfirmed,
        ] {
            assert!(waits_for_exit(&outcome));
        }
        assert!(!waits_for_exit(&LaunchOutcome::Exited {
            status: "exit status: 0".into(),
        }));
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
            profile: PathBuf::from(format!("/data/profiles/{id}")),
            needs_setup: false,
            wine_prefix: None,
        }
    }

    pub(super) fn snapshot() -> Snapshot {
        Snapshot {
            games: vec![
                game(1, "Example", RunnerKind::Native),
                game(2, "Windows Game", RunnerKind::Umu),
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
            Bitmap::from_rgba(220, 124, vec![0x33; 220 * 124 * 4]).unwrap(),
        );
        let (target, _) = render(app);
        if let Ok(path) = std::env::var("CPUI_SNAPSHOT") {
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
    fn profiles_page_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.snapshot = Some(super::render_tests::snapshot());
        app.view = View::Manage;
        app.manage = ManageTab::Profiles;
        app.profiles = Some(vec![ProfileSummary {
            id: 7,
            directory: PathBuf::from("/data/profiles/7"),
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
