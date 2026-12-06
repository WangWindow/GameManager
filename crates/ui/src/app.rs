//! The pass-1 library, launch flow and editor presented with CPUI widgets.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use cpui::{App, AppControl, IconName, Tone, Ui, Waker};

use gamemanager_api::{
    ApiError, Context, Event, GameSummary, LaunchError, LaunchExit, LaunchOutcome, LaunchReport,
    Message, OperationProgress, RunnerKind,
};

use crate::editor::EditorForm;

/// Row height for the virtual library list.
const ROW_HEIGHT: f32 = 44.0;

/// The runner choices offered by the editor's select.
const RUNNERS: [(RunnerKind, &str); 4] = [
    (RunnerKind::Native, "Native"),
    (RunnerKind::Nwjs, "NW.js"),
    (RunnerKind::Umu, "UMU"),
    (RunnerKind::External, "External"),
];

/// Work finished on a background thread, drained at the top of every frame.
enum Job {
    Snapshot(Result<Event, ApiError>),
    Saved(Result<Event, ApiError>),
    Launched {
        generation: u64,
        id: u64,
        title: String,
        runner: RunnerKind,
        result: Result<LaunchReport, LaunchError>,
    },
    LaunchExit {
        generation: u64,
        id: u64,
        title: String,
        runner: RunnerKind,
        result: Result<LaunchExit, ApiError>,
    },
    Progress(OperationProgress),
}

/// A surviving launch that may still report its final exit.
struct PendingLaunch {
    generation: u64,
    id: u64,
    log: Option<PathBuf>,
}

/// One actionable launch message shown above the library.
#[derive(Clone)]
struct LaunchFeedback {
    game_id: u64,
    heading: String,
    message: String,
    tone: Tone,
    log: Option<PathBuf>,
    missing_entry: Option<PathBuf>,
}

/// The one window's presentation state.
pub(crate) struct GameManager {
    context: Arc<dyn Context>,
    tx: Sender<Job>,
    rx: Receiver<Job>,
    waker: Option<Waker>,
    games: Vec<GameSummary>,
    loaded: bool,
    error: Option<String>,
    status: String,
    search: String,
    busy: Option<String>,
    progress: Option<OperationProgress>,
    launch_feedback: Option<LaunchFeedback>,
    pending_launch: Option<PendingLaunch>,
    launch_generation: u64,
    /// An exit that arrived before its initial report, keyed by attempt.
    early_exits: std::collections::HashMap<(u64, u64), Result<LaunchExit, ApiError>>,
    editor: Option<EditorForm>,
    close_editor: bool,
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
            games: Vec::new(),
            loaded: false,
            error: None,
            status: String::new(),
            search: String::new(),
            busy: None,
            progress: None,
            launch_feedback: None,
            pending_launch: None,
            launch_generation: 0,
            early_exits: std::collections::HashMap::new(),
            editor: None,
            close_editor: false,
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
                    Ok(Event::Snapshot(snapshot)) => {
                        self.games = snapshot.games;
                        self.loaded = true;
                        self.error = None;
                    }
                    Ok(_) => self.error = Some("Unexpected snapshot response".into()),
                    Err(error) => self.error = Some(error.message),
                }
            }
            Job::Saved(result) => {
                self.busy = None;
                self.progress = None;
                match result {
                    Ok(Event::GameSaved { .. }) => {
                        self.status = "Saved".into();
                        self.close_editor = true;
                        self.load_snapshot();
                    }
                    Ok(_) => self.status = "Unexpected save response".into(),
                    Err(error) => {
                        self.status = format!("Could not save: {}", error.message);
                    }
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
                        let status = launch_status(&report, runner);
                        self.status = status;
                        if waits_for_exit(&report.outcome) {
                            let log = report.log;
                            self.pending_launch = Some(PendingLaunch {
                                generation,
                                id,
                                log: log.clone(),
                            });
                            // A process can exit between `launch` returning and the
                            // initial report reaching this thread. Keep that exit
                            // instead of dropping it because no pending launch
                            // existed yet.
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

    fn load_snapshot(&mut self) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some("Loading library…".into());
        self.progress = None;
        self.error = None;
        self.spawn_dispatch(Message::Snapshot, Job::Snapshot);
    }

    /// Runs one message off-thread and sends progress and the final result back.
    fn spawn_dispatch(&self, message: Message, finish: fn(Result<Event, ApiError>) -> Job) {
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let context = self.context.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let progress_tx = tx.clone();
            let progress_waker = waker.clone();
            let result = context.dispatch_with_progress(message, &mut |update| {
                let _ = progress_tx.send(Job::Progress(update));
                progress_waker.wake();
            });
            let _ = tx.send(finish(result));
            waker.wake();
        });
    }

    fn start_launch(&mut self, id: u64) {
        if self.busy.is_some() {
            return;
        }
        let Some(game) = self.games.iter().find(|game| game.id == id).cloned() else {
            self.status = "That game is no longer in the library.".into();
            return;
        };
        let Some(waker) = self.waker.clone() else {
            return;
        };
        let starting = format!("Starting {}…", game.title);
        self.busy = Some(starting.clone());
        self.status = starting;
        self.progress = None;
        self.launch_feedback = None;
        self.pending_launch = None;
        self.early_exits.clear();
        self.launch_generation = self.launch_generation.wrapping_add(1);
        let generation = self.launch_generation;

        let context = self.context.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let id = game.id;
            let title = game.title;
            let runner = game.runner;
            let exit_tx = tx.clone();
            let exit_waker = waker.clone();
            let exit_title = title.clone();
            let result = context.launch(
                id,
                Some(Box::new(move |exit| {
                    let _ = exit_tx.send(Job::LaunchExit {
                        generation,
                        id,
                        title: exit_title,
                        runner,
                        result: exit,
                    });
                    exit_waker.wake();
                })),
            );
            let _ = tx.send(Job::Launched {
                generation,
                id,
                title,
                runner,
                result,
            });
            waker.wake();
        });
    }

    fn open_editor(&mut self, ui: &mut Ui<'_>, id: Option<u64>) {
        if self.busy.is_some() {
            return;
        }
        let form = match id {
            Some(id) => {
                let Some(game) = self.games.iter().find(|game| game.id == id).cloned() else {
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

    fn open_feedback_editor(&mut self, ui: &mut Ui<'_>, feedback: &LaunchFeedback) {
        if self.busy.is_some() {
            return;
        }
        let Some(game) = self
            .games
            .iter()
            .find(|game| game.id == feedback.game_id)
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

    fn save_editor(&mut self, form: EditorForm) {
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
        self.busy = Some("Saving…".into());
        self.progress = None;
        self.spawn_dispatch(message, Job::Saved);
    }

    fn visible_games(&self) -> Vec<GameSummary> {
        let query = self.search.trim().to_lowercase();
        self.games
            .iter()
            .filter(|game| {
                query.is_empty()
                    || game.title.to_lowercase().contains(&query)
                    || game.entry.to_string_lossy().to_lowercase().contains(&query)
            })
            .cloned()
            .collect()
    }

    fn library(&mut self, ui: &mut Ui<'_>) {
        let theme = ui.theme();
        let busy = self.busy.is_some();
        let loaded = self.loaded;
        let game_count = self.games.len();
        let mut retry = false;

        ui.column().fill().children(|ui| {
            ui.row().w_fill().items_center().gap(12).children(|ui| {
                ui.title("GameManager");
                ui.spacer();
                if ui
                    .button("Refresh")
                    .icon(IconName::Refresh)
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    self.load_snapshot();
                }
                if ui
                    .button("Add game")
                    .icon(IconName::Plus)
                    .primary()
                    .disabled(busy)
                    .clicked()
                {
                    self.open_editor(ui, None);
                }
            });
            ui.row()
                .w_fill()
                .items_center()
                .px(10)
                .bg(theme.muted)
                .rounded_md()
                .children(|ui| {
                    ui.text_input(&mut self.search)
                        .icon(IconName::Search)
                        .placeholder("Search games")
                        .w_fill();
                });

            if loaded && let Some(error) = self.error.clone() {
                let mut retry_now = false;
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.alert(error).danger().title("Could not refresh library");
                    if ui.button("Retry").outline().small().clicked() {
                        retry_now = true;
                    }
                });
                retry |= retry_now;
            }

            if let Some(feedback) = self.launch_feedback.clone() {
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
                    self.open_feedback_editor(ui, &feedback);
                }
            }

            if !loaded {
                if let Some(error) = self.error.clone() {
                    let mut retry_now = false;
                    ui.empty("Could not load library")
                        .icon(IconName::Error)
                        .description(error)
                        .children(|ui| {
                            if ui.button("Retry").primary().clicked() {
                                retry_now = true;
                            }
                        });
                    retry |= retry_now;
                } else {
                    ui.empty("Loading library…")
                        .icon(IconName::Refresh)
                        .description("Reading your library.");
                }
            } else {
                let rows = self.visible_games();
                if rows.is_empty() {
                    if self.games.is_empty() {
                        let mut add = false;
                        ui.empty("No games yet")
                            .icon(IconName::Play)
                            .description("Add a game to start building your library.")
                            .children(|ui| {
                                if ui.button("Add game").primary().clicked() {
                                    add = true;
                                }
                            });
                        if add {
                            self.open_editor(ui, None);
                        }
                    } else {
                        ui.empty("No matches")
                            .icon(IconName::Search)
                            .description("Try a different search.");
                    }
                } else {
                    let mut play = None;
                    let mut edit = None;
                    ui.list(rows.len())
                        .row_height(ROW_HEIGHT)
                        .fill()
                        .show(|ui, index| {
                            let game = &rows[index];
                            ui.key(game.id, |ui| {
                                ui.row()
                                    .w_fill()
                                    .h(ROW_HEIGHT)
                                    .px(14)
                                    .gap(10)
                                    .items_center()
                                    .children(|ui| {
                                        ui.text(&game.title).truncate().w_fill();
                                        ui.badge(game.runner.label());
                                        if ui
                                            .button("Play")
                                            .icon(IconName::Play)
                                            .small()
                                            .disabled(busy)
                                            .clicked()
                                        {
                                            play = Some(game.id);
                                        }
                                        if ui
                                            .button("Edit")
                                            .icon(IconName::Edit)
                                            .outline()
                                            .small()
                                            .disabled(busy)
                                            .clicked()
                                        {
                                            edit = Some(game.id);
                                        }
                                    });
                            });
                        });
                    if let Some(id) = play {
                        self.start_launch(id);
                    }
                    if let Some(id) = edit {
                        self.open_editor(ui, Some(id));
                    }
                }
            }

            let status = if let Some(busy) = &self.busy {
                busy.clone()
            } else if let Some(progress) = self.progress {
                progress_text(progress)
            } else {
                self.status.clone()
            };
            ui.row()
                .w_fill()
                .items_center()
                .gap(8)
                .px(14)
                .py(6)
                .bg(theme.muted)
                .children(|ui| {
                    if status.is_empty() {
                        ui.text("Ready").text_sm().muted().w_fill();
                    } else {
                        ui.text(status).text_sm().muted().truncate().w_fill();
                    }
                    ui.text(format!("{game_count} games")).text_sm().muted();
                });
        });

        if retry {
            self.load_snapshot();
        }
    }

    fn editor_dialog(&mut self, ui: &mut Ui<'_>) {
        let Some(mut form) = self.editor.take() else {
            return;
        };
        if !ui.is_dialog_open("editor") {
            self.editor = None;
            return;
        }
        let busy = self.busy.is_some();
        let is_new = form.id.is_none();
        let mut cancel = false;
        let mut save = false;

        ui.dialog("editor")
            .title(if is_new { "Add game" } else { "Edit game" })
            .children(|ui| {
                if let Some(missing) = &form.recovery_missing {
                    ui.alert(format!(
                        "The recorded entry no longer exists: {}",
                        missing.display()
                    ))
                    .warning();
                }
                ui.scroll().max_h(460).w_fill().children(|ui| {
                    ui.form().children(|ui| {
                        ui.field("Title").children(|ui| {
                            ui.text_input(&mut form.title)
                                .placeholder("Display name")
                                .w_fill()
                                .disabled(busy);
                        });
                        ui.field("Entry")
                            .description("Executable, script, HTML, or a folder.")
                            .children(|ui| {
                                ui.text_input(&mut form.entry)
                                    .placeholder("/path/to/game")
                                    .w_fill()
                                    .disabled(busy);
                            });
                        ui.field("Working directory")
                            .description("Blank uses the entry's folder.")
                            .children(|ui| {
                                ui.text_input(&mut form.root)
                                    .placeholder("Optional")
                                    .w_fill()
                                    .disabled(busy);
                            });
                        ui.field("Arguments")
                            .description("One literal argument per line.")
                            .children(|ui| {
                                ui.text_input(&mut form.arguments)
                                    .placeholder("--fullscreen")
                                    .multiline(3)
                                    .w_fill()
                                    .disabled(busy);
                            });
                        ui.field("Runner").children(|ui| {
                            if ui
                                .select(&mut form.runner, &RUNNERS)
                                .w_fill()
                                .disabled(busy)
                                .changed()
                            {
                                form.runner_changed = true;
                            }
                        });
                        if form.runner == RunnerKind::External {
                            ui.field("External command")
                                .description("Bare names resolve through PATH.")
                                .children(|ui| {
                                    ui.text_input(&mut form.command)
                                        .placeholder("/usr/bin/program")
                                        .w_fill()
                                        .disabled(busy);
                                });
                        }
                        if !form.runner_changed && form.id.is_none() {
                            ui.text("The runner is inferred from the entry until you change it.")
                                .text_sm()
                                .muted();
                        }
                    });
                });
                let can_save = !form.title.trim().is_empty() && !form.entry.trim().is_empty();
                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button("Cancel").outline().disabled(busy).clicked() {
                        cancel = true;
                    }
                    if ui
                        .button("Save")
                        .primary()
                        .disabled(busy || !can_save)
                        .clicked()
                    {
                        save = true;
                    }
                });
            });

        if cancel {
            ui.close_dialog("editor");
            self.editor = None;
        } else if save {
            self.save_editor(form);
        } else if !ui.is_dialog_open("editor") {
            self.editor = None;
        } else {
            self.editor = Some(form);
        }
    }
}

#[cfg(test)]
mod channel_order_tests {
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
        ) -> Result<LaunchReport, LaunchError> {
            Err(LaunchError::from(ApiError::new("unused")))
        }
    }

    fn started() -> LaunchReport {
        LaunchReport {
            title: "Example".into(),
            outcome: LaunchOutcome::Started,
            log: None,
        }
    }

    #[test]
    fn an_exit_before_the_initial_report_is_not_lost() {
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
            result: Ok(started()),
        });
        let feedback = app.launch_feedback.expect("stored exit is applied");
        assert_eq!(feedback.game_id, 7);
        assert!(feedback.message.contains("exit code 9"));
    }

    fn sample_game(id: u64, title: &str, runner: RunnerKind) -> GameSummary {
        GameSummary {
            id,
            title: title.into(),
            root: PathBuf::from("/games/Example"),
            entry: PathBuf::from("/games/Example/game.sh"),
            runner,
            command: None,
            arguments: vec!["--probe".into(), "two words".into()],
            cover: None,
            cover_image: None,
            profile: PathBuf::from("/data/profiles/7"),
            needs_setup: false,
            wine_prefix: None,
        }
    }

    #[test]
    fn library_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.loaded = true;
        app.games = vec![
            sample_game(1, "Example", RunnerKind::Native),
            sample_game(2, "Windows Game", RunnerKind::Umu),
        ];
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);

        let snapshot = target.snapshot();
        let first = snapshot.pixels[0];
        assert!(snapshot.pixels.iter().any(|pixel| *pixel != first));

        if let Ok(path) = std::env::var("CPUI_SNAPSHOT") {
            let mut ppm = format!("P6\n{} {}\n255\n", snapshot.width, snapshot.height).into_bytes();
            for pixel in &snapshot.pixels {
                ppm.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]);
            }
            std::fs::write(path, ppm).unwrap();
        }
    }

    struct WithDialog(GameManager);

    impl App for WithDialog {
        fn ui(&mut self, ui: &mut Ui<'_>) {
            ui.open_dialog("editor");
            self.0.ui(ui);
        }
    }

    #[test]
    fn editor_renders_offscreen() {
        let mut app = GameManager::new(Arc::new(UnusedContext));
        app.loaded = true;
        app.games = vec![sample_game(1, "Example", RunnerKind::Native)];
        app.editor = Some(EditorForm::new());
        let mut app = WithDialog(app);
        let mut target = cpui::Offscreen::new(1180.0, 780.0, 1.0).unwrap();
        let mut context = cpui::Context::new(cpui::Theme::dark());
        let output = context.frame(&mut target, &mut app);
        assert!(output.damaged > 0.0);
        // The dialog is painted on the frame after it is opened.
        context.frame(&mut target, &mut app);

        if let Ok(path) = std::env::var("CPUI_EDITOR_SNAPSHOT") {
            let snapshot = target.snapshot();
            let mut ppm = format!("P6\n{} {}\n255\n", snapshot.width, snapshot.height).into_bytes();
            for pixel in &snapshot.pixels {
                ppm.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8]);
            }
            std::fs::write(path, ppm).unwrap();
        }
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

impl App for GameManager {
    fn update(&mut self, app: &mut AppControl<'_>) {
        if self.waker.is_none() {
            self.waker = Some(app.waker());
            self.load_snapshot();
        }
        self.drain_jobs();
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

        self.library(ui);
        self.editor_dialog(ui);
    }
}

/// What the startup observation did and did not confirm. `Started` is a
/// running process, not an observed game window.
fn launch_status(report: &LaunchReport, runner: RunnerKind) -> String {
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
fn waits_for_exit(outcome: &LaunchOutcome) -> bool {
    !matches!(outcome, LaunchOutcome::Exited { .. })
}

fn runner_actor(runner: RunnerKind) -> &'static str {
    match runner {
        RunnerKind::Native => "The game",
        RunnerKind::Nwjs => "NW.js",
        RunnerKind::Umu => "UMU",
        RunnerKind::External => "The custom command",
    }
}

fn progress_text(progress: OperationProgress) -> String {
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

    #[test]
    fn unconfirmed_startup_is_not_a_failure_message() {
        let status = launch_status(&report(LaunchOutcome::Unconfirmed), RunnerKind::Native);
        assert!(status.contains("startup could not be confirmed"));
        assert!(!status.to_lowercase().contains("window opened"));
    }
}
