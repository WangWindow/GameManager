//! Editable dialog/page drafts and their translation into API messages.

use std::path::PathBuf;

use gamemanager_ui_kit::backend::component::input::{InputState, TextareaState};
use gamemanager_ui_kit::backend::{AppContext as _, Entity, PathPromptOptions};

use gamemanager_api::{GameDraft, GameSummary, RunnerKind, ScanCandidate, ScanOptions};

/// Wayland's file chooser exposes file and directory selection as separate modes.
///
/// Both picks feed the same entry field; the application detects the launch
/// target from the resulting path, so there is no package-specific mode.
#[derive(Clone, Copy)]
pub(super) enum EntryPick {
    File,
    Folder,
}

impl EntryPick {
    pub(super) fn prompt(self) -> PathPromptOptions {
        let files = matches!(self, Self::File);
        PathPromptOptions {
            files,
            directories: !files,
            multiple: false,
            prompt: Some(match self {
                Self::File => "Choose game file".into(),
                Self::Folder => "Choose game folder".into(),
            }),
        }
    }
}

/// A moved or missing entry that should be resolved in the game editor.
#[derive(Clone, Debug)]
pub(super) struct EditorRecovery {
    pub(super) missing_entry: PathBuf,
}

/// One editable game record. Fields stay as text until the application validates.
pub(super) struct EditorForm {
    pub(super) id: Option<u64>,
    pub(super) title: Entity<InputState>,
    pub(super) entry: Entity<InputState>,
    pub(super) root: Entity<InputState>,
    pub(super) command: Entity<InputState>,
    pub(super) arguments: Entity<TextareaState>,
    pub(super) cover: Entity<InputState>,
    pub(super) runner: RunnerKind,
    pub(super) explicit_runner: bool,
    pub(super) wine_prefix: Option<String>,
    pub(super) profile: Option<PathBuf>,
    pub(super) profile_field: Option<Entity<InputState>>,
    pub(super) recovery: Option<EditorRecovery>,
}

/// A one-line draft for a new exclusion rule and its inline error.
pub(super) struct ExclusionDraft {
    pub(super) input: Entity<InputState>,
    pub(super) error: Option<String>,
}

impl ExclusionDraft {
    pub(super) fn new(
        placeholder: &'static str,
        window: &mut gamemanager_ui_kit::backend::Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) -> Self {
        Self {
            input: cx.new(|cx| InputState::new(window, cx).placeholder(placeholder)),
            error: None,
        }
    }

    /// Clears the typed rule and any inline error after a successful add.
    pub(super) fn clear(
        &mut self,
        window: &mut gamemanager_ui_kit::backend::Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) {
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.error = None;
    }
}

/// Transient scan inputs, options, and results.
pub(super) struct ScanForm {
    pub(super) directory: Option<PathBuf>,
    pub(super) directory_field: Entity<InputState>,
    pub(super) depth: usize,
    pub(super) exclude: Vec<String>,
    pub(super) exclude_draft: ExclusionDraft,
    pub(super) preferred: RunnerKind,
    pub(super) candidates: Vec<ScanCandidate>,
    pub(super) selected: Vec<bool>,
    pub(super) entry: Vec<usize>,
    pub(super) scanned: bool,
    pub(super) scanning: bool,
}

impl EditorForm {
    pub(super) fn new(
        game: Option<&GameSummary>,
        recovery: Option<EditorRecovery>,
        window: &mut gamemanager_ui_kit::backend::Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) -> Self {
        let root = game.map(|game| game.root.to_string_lossy().into_owned());
        let profile = game.map(|game| game.profile.clone());
        let profile_field = profile.as_ref().map(|profile| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(profile.to_string_lossy().into_owned())
                    .placeholder("Not created yet")
            })
        });
        Self {
            id: game.map(|game| game.id),
            title: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(game.map_or("", |game| game.title.as_str()))
                    .placeholder("Display name")
            }),
            entry: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(
                        game.map(|game| game.entry.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    )
                    .placeholder("Executable, script, HTML, folder, or input file")
            }),
            root: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(root.unwrap_or_default())
                    .placeholder("Inferred from the entry when blank")
            }),
            command: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(
                        game.and_then(|game| game.command.as_ref())
                            .map(|path| path.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    )
                    .placeholder("Executable name or absolute command path")
            }),
            arguments: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .auto_grow(2, 6)
                    .default_value(
                        game.map(|game| game.arguments.join("\n"))
                            .unwrap_or_default(),
                    )
                    .placeholder("One literal argument per line")
            }),
            cover: cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(
                        game.and_then(|game| game.cover.as_ref())
                            .map(|path| path.to_string_lossy().into_owned())
                            .unwrap_or_default(),
                    )
                    .placeholder("Optional image; automatic cover otherwise")
            }),
            runner: game.map_or(RunnerKind::Native, |game| game.runner),
            explicit_runner: game.is_some(),
            wine_prefix: game.and_then(|game| game.wine_prefix.clone()),
            profile,
            profile_field,
            recovery,
        }
    }

    pub(super) fn draft(&self, cx: &gamemanager_ui_kit::backend::App) -> GameDraft {
        GameDraft {
            title: self.title.read(cx).value().trim().to_owned(),
            root: path_field(&self.root.read(cx).value()),
            entry: PathBuf::from(self.entry.read(cx).value().trim()),
            runner: self.runner,
            explicit_runner: self.explicit_runner,
            command: path_field(&self.command.read(cx).value()),
            arguments: argument_lines(&self.arguments.read(cx).value()),
            cover: path_field(&self.cover.read(cx).value()),
            wine_prefix: (self.runner == RunnerKind::Umu)
                .then(|| self.wine_prefix.clone())
                .flatten(),
        }
    }
}

impl ScanForm {
    pub(super) fn new(
        options: ScanOptions,
        window: &mut gamemanager_ui_kit::backend::Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) -> Self {
        Self {
            directory: None,
            directory_field: cx
                .new(|cx| InputState::new(window, cx).placeholder("Choose a folder to scan")),
            depth: options.depth,
            exclude: options.exclude,
            exclude_draft: ExclusionDraft::new("New exclusion regex", window, cx),
            preferred: options.preferred,
            candidates: Vec::new(),
            selected: Vec::new(),
            entry: Vec::new(),
            scanned: false,
            scanning: false,
        }
    }

    pub(super) fn set_directory(
        &mut self,
        path: PathBuf,
        window: &mut gamemanager_ui_kit::backend::Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) {
        let value = path.to_string_lossy().into_owned();
        self.directory_field
            .update(cx, |input, cx| input.set_value(value, window, cx));
        self.directory = Some(path);
    }

    pub(super) fn options(&self) -> ScanOptions {
        ScanOptions {
            depth: self.depth,
            exclude: self.exclude.clone(),
            preferred: self.preferred,
        }
    }
}

pub(super) fn argument_lines(value: &str) -> Vec<String> {
    if value.is_empty() {
        Vec::new()
    } else {
        value.split('\n').map(str::to_owned).collect()
    }
}

pub(super) fn path_field(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}
