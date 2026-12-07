//! Add/Edit dialog and its draft state.

use std::path::{Path, PathBuf};

use cpui::{FileDialog, IconName, Ui};

use gamemanager_api::{GameDraft, GameSummary, RunnerKind};

use crate::app::GameManager;
use crate::design::{CONTROL_GAP, SECTION_GAP, breadcrumb, section_label};

/// Which path a file dialog fills.
#[derive(Clone, Copy)]
pub(crate) enum PathPick {
    Entry,
    Root,
    Cover,
    Command,
}

/// One editable game record. Fields stay as text until the application validates.
pub(crate) struct EditorForm {
    pub(crate) id: Option<u64>,
    pub(crate) title: String,
    pub(crate) entry: String,
    pub(crate) root: String,
    pub(crate) command: String,
    pub(crate) arguments: String,
    pub(crate) runner: RunnerKind,
    /// True once the user picks a runner, or for an existing game.
    pub(crate) runner_changed: bool,
    /// The existing cover, kept when the text field is blank.
    pub(crate) cover: Option<PathBuf>,
    /// The editable cover path text.
    pub(crate) cover_text: String,
    /// The selected named prefix; `None` keeps the default prefix.
    pub(crate) wine_prefix: Option<String>,
    /// Existing profile directory, if the game is already stored.
    pub(crate) profile: Option<PathBuf>,
    /// A moved or missing entry that should be resolved in this editor.
    pub(crate) recovery_missing: Option<PathBuf>,
}

impl EditorForm {
    /// A blank draft for a new game. The runner is inferred until it is changed.
    pub(crate) fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            entry: String::new(),
            root: String::new(),
            command: String::new(),
            arguments: String::new(),
            runner: RunnerKind::Native,
            runner_changed: false,
            cover: None,
            cover_text: String::new(),
            wine_prefix: None,
            profile: None,
            recovery_missing: None,
        }
    }

    /// A draft that preserves every current field of an existing game.
    pub(crate) fn from_game(game: &GameSummary) -> Self {
        Self {
            id: Some(game.id),
            title: game.title.clone(),
            entry: game.entry.to_string_lossy().into_owned(),
            root: game.root.to_string_lossy().into_owned(),
            command: game
                .command
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            arguments: game.arguments.join("\n"),
            runner: game.runner,
            runner_changed: true,
            cover: game.cover.clone(),
            cover_text: game
                .cover
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            wine_prefix: game.wine_prefix.clone(),
            profile: Some(game.profile.clone()),
            recovery_missing: None,
        }
    }

    /// The message payload for `AddGame` or `UpdateGame`.
    pub(crate) fn draft(&self) -> GameDraft {
        GameDraft {
            title: self.title.trim().to_owned(),
            root: path_field(&self.root),
            entry: PathBuf::from(self.entry.trim()),
            runner: self.runner,
            explicit_runner: self.id.is_some() || self.runner_changed,
            command: path_field(&self.command),
            arguments: argument_lines(&self.arguments),
            cover: path_field(&self.cover_text).or(self.cover.clone()),
            wine_prefix: (self.runner == RunnerKind::Umu)
                .then(|| self.wine_prefix.clone())
                .flatten(),
        }
    }
}

/// One literal argument per line, preserving empty and padded lines.
pub(crate) fn argument_lines(value: &str) -> Vec<String> {
    if value.is_empty() {
        Vec::new()
    } else {
        value.split('\n').map(str::to_owned).collect()
    }
}

/// A blank path stays `None`; whitespace around a real path is trimmed.
pub(crate) fn path_field(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

/// Draws the dialog and applies file-picker results.
pub(crate) fn editor_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(mut form) = app.editor.take() else {
        return;
    };
    if !ui.is_dialog_open("editor") {
        app.editor = None;
        return;
    }

    if let Some(pick) = app.file_pick
        && let Some(paths) = ui.file_dialog_result("pick")
    {
        app.file_pick = None;
        if let Some(path) = paths.first() {
            apply_pick(&mut form, pick, path);
        }
    }

    let busy = app.busy.is_some();
    let is_new = form.id.is_none();
    let mut prefix_options: Vec<(String, String)> = vec![(String::new(), "Default".into())];
    if let Some(snapshot) = app.snapshot.as_ref() {
        for prefix in &snapshot.wine_list {
            prefix_options.push((prefix.id.clone(), prefix.id.clone()));
        }
    }
    let mut selected_prefix = form.wine_prefix.clone().unwrap_or_default();
    if !selected_prefix.is_empty() && !prefix_options.iter().any(|(id, _)| id == &selected_prefix) {
        prefix_options.push((selected_prefix.clone(), selected_prefix.clone()));
    }
    let mut cancel = false;
    let mut save = false;
    let mut pick = None;
    let mut open_log = false;
    let mut open_profile = false;
    let mut remove = false;

    ui.dialog("editor")
        .title(if is_new { "Add game" } else { "Game settings" })
        .children(|ui| {
            breadcrumb(
                ui,
                "GameManager",
                if is_new { "Add game" } else { "Game settings" },
                "",
            );
            if let Some(missing) = &form.recovery_missing {
                ui.alert(format!(
                    "The recorded entry no longer exists: {}",
                    missing.display()
                ))
                .warning();
            }
            ui.scroll().max_h(460).w_fill().children(|ui| {
                ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
                    section_label(ui, "Identity");
                    ui.card().children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            form_row(ui, "Title", None, |ui| {
                                ui.text_input(&mut form.title)
                                    .placeholder("Display name")
                                    .w_fill()
                                    .autofocus()
                                    .disabled(busy);
                            });
                            ui.separator();
                            form_row(
                                ui,
                                "Entry",
                                Some("Executable, script, HTML, or a folder."),
                                |ui| {
                                let changed = ui
                                    .text_input(&mut form.entry)
                                    .placeholder("/path/to/game")
                                    .w_fill()
                                    .disabled(busy)
                                    .changed();
                                if changed && form.title.trim().is_empty() {
                                    form.title =
                                        GameSummary::title_for(Path::new(&form.entry));
                                }
                                ui.row().w_fill().justify_end().children(|ui| {
                                    if ui.button("Browse…").small().disabled(busy).clicked() {
                                        pick = Some(PathPick::Entry);
                                    }
                                });
                            });
                            ui.separator();
                            form_row(
                                ui,
                                "Working directory",
                                Some("Blank uses the entry's folder."),
                                |ui| {
                                    ui.text_input(&mut form.root)
                                        .placeholder("Optional")
                                        .w_fill()
                                        .disabled(busy);
                                    ui.row().w_fill().justify_end().children(|ui| {
                                        if ui.button("Browse…").small().disabled(busy).clicked()
                                        {
                                            pick = Some(PathPick::Root);
                                        }
                                    });
                                },
                            );
                            ui.separator();
                            form_row(
                                ui,
                                "Cover",
                                Some("Optional image, or a Windows EXE to use its icon."),
                                |ui| {
                                    ui.text_input(&mut form.cover_text)
                                        .placeholder("Optional image or .exe")
                                        .w_fill()
                                        .disabled(busy);
                                    ui.row().w_fill().justify_end().children(|ui| {
                                        if ui.button("Browse…").small().disabled(busy).clicked()
                                        {
                                            pick = Some(PathPick::Cover);
                                        }
                                    });
                                },
                            );
                        });
                    });

                    section_label(ui, "Launch");
                    ui.card().children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            form_row(
                                ui,
                                "Runner",
                                (!form.runner_changed && form.id.is_none())
                                    .then_some("The runner is inferred from the entry."),
                                |ui| {
                                if ui
                                    .select(&mut form.runner, &RUNNERS)
                                    .w_fill()
                                    .disabled(busy)
                                    .changed()
                                {
                                    form.runner_changed = true;
                                }
                                if !form.runner_changed && form.id.is_none() {
                                    ui.text(
                                        "The runner is inferred from the entry until you change it.",
                                    )
                                    .text_sm()
                                    .muted();
                                }
                            });
                            if form.runner == RunnerKind::Umu {
                                ui.separator();
                                form_row(
                                    ui,
                                    "Wine prefix",
                                    Some("The default prefix is used when none is chosen."),
                                    |ui| {
                                        ui.select(&mut selected_prefix, &prefix_options)
                                            .w_fill()
                                            .disabled(busy);
                                    },
                                );
                            }
                            if form.runner == RunnerKind::External {
                                ui.separator();
                                form_row(
                                    ui,
                                    "External command",
                                    Some("Bare names resolve through PATH."),
                                    |ui| {
                                        ui.text_input(&mut form.command)
                                            .placeholder("/usr/bin/program")
                                            .w_fill()
                                            .disabled(busy);
                                        ui.row().w_fill().justify_end().children(|ui| {
                                            if ui.button("Browse…").small().disabled(busy).clicked()
                                            {
                                                pick = Some(PathPick::Command);
                                            }
                                        });
                                    },
                                );
                            }
                            ui.separator();
                            form_row(
                                ui,
                                "Arguments",
                                Some("One literal argument per line."),
                                |ui| {
                                    ui.text_input(&mut form.arguments)
                                        .placeholder("--fullscreen")
                                        .multiline(3)
                                        .w_fill()
                                        .disabled(busy);
                                },
                            );
                        });
                    });

                    if let Some(profile) = &form.profile {
                        let exists = profile.is_dir();
                        section_label(ui, "Storage");
                        ui.card().children(|ui| {
                            form_row(
                                ui,
                                "Profile",
                                Some(if exists {
                                    "Saves and configuration created by the game."
                                } else {
                                    "Created when the game first starts."
                                }),
                                |ui| {
                                    ui.text(profile.display())
                                        .mono()
                                        .text_sm()
                                        .muted()
                                        .truncate()
                                        .w_fill();
                                    ui.row().w_fill().justify_end().children(|ui| {
                                        if ui
                                            .button("Open folder")
                                            .small()
                                            .outline()
                                            .disabled(!exists || busy)
                                            .clicked()
                                        {
                                            open_profile = true;
                                        }
                                    });
                                },
                            );
                        });
                    }

                    if !is_new {
                        section_label(ui, "Maintenance");
                        ui.card().children(|ui| {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(CONTROL_GAP)
                                .children(|ui| {
                                    if ui
                                        .button("Open launch log")
                                        .small()
                                        .ghost()
                                        .icon(IconName::FileText)
                                        .icon_only()
                                        .tooltip("Open launch log")
                                        .clicked()
                                    {
                                        open_log = true;
                                    }
                                    ui.spacer();
                                    if ui
                                        .button("Remove from library")
                                        .small()
                                        .ghost()
                                        .icon(IconName::Trash)
                                        .icon_only()
                                        .tooltip("Remove from library")
                                        .disabled(busy)
                                        .clicked()
                                    {
                                        remove = true;
                                    }
                                });
                        });
                    }
                });
            });
            ui.row().w_fill().justify_end().gap(8).children(|ui| {
                if ui.button("Cancel").outline().disabled(busy).clicked() {
                    cancel = true;
                }
                let can_save =
                    !form.title.trim().is_empty() && !form.entry.trim().is_empty();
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

    form.wine_prefix =
        (form.runner == RunnerKind::Umu && !selected_prefix.is_empty()).then_some(selected_prefix);
    if open_profile
        && let Some(profile) = &form.profile
        && profile.is_dir()
        && std::process::Command::new("xdg-open")
            .arg(profile)
            .spawn()
            .is_err()
    {
        ui.toast("Could not open the profile folder").danger();
    }
    if open_log && let Some(id) = form.id {
        app.reveal_launch_log(id, ui);
    }
    if remove && let Some(id) = form.id {
        ui.close_dialog("editor");
        app.editor = None;
        app.remove_id = Some(id);
        ui.open_dialog("remove");
        return;
    }
    if let Some(pick) = pick {
        app.file_pick = Some(pick);
        ui.show_file_dialog("pick", dialog_for(pick));
    }
    if cancel {
        ui.close_dialog("editor");
        app.editor = None;
    } else if save {
        app.save_editor(form);
    } else if !ui.is_dialog_open("editor") {
        app.editor = None;
    } else {
        app.editor = Some(form);
    }
}

fn dialog_for(pick: PathPick) -> FileDialog {
    match pick {
        PathPick::Root => FileDialog::open_folder().title("Choose working directory"),
        PathPick::Entry => FileDialog::open_file().title("Choose game entry"),
        PathPick::Cover => FileDialog::open_file()
            .title("Choose a cover image or Windows EXE")
            .filter(
                "Images and Windows icons",
                &["png", "jpg", "jpeg", "webp", "ico", "exe"],
            ),
        PathPick::Command => FileDialog::open_file().title("Choose external command"),
    }
}

/// Draws a settings-style label and control row used by the game editor.
fn form_row(
    ui: &mut Ui<'_>,
    label: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row()
        .w_fill()
        .items_center()
        .gap(12)
        .py(6)
        .children(|ui| {
            ui.column().w(116).children(|ui| {
                let label = ui.text(label);
                if let Some(description) = description {
                    label.tooltip(description);
                }
            });
            ui.column().w_fill().gap(6).children(control);
        });
}

fn apply_pick(form: &mut EditorForm, pick: PathPick, path: &Path) {
    let text = path.to_string_lossy().into_owned();
    match pick {
        PathPick::Entry => {
            form.entry = text;
            if form.title.trim().is_empty() {
                form.title = GameSummary::title_for(path);
            }
        }
        PathPick::Root => form.root = text,
        PathPick::Cover => {
            form.cover_text = text;
            form.cover = Some(path.to_path_buf());
        }
        PathPick::Command => form.command = text,
    }
}

const RUNNERS: [(RunnerKind, &str); 4] = [
    (RunnerKind::Native, "Native"),
    (RunnerKind::Nwjs, "NW.js"),
    (RunnerKind::Umu, "UMU"),
    (RunnerKind::External, "External"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> GameSummary {
        GameSummary {
            id: 7,
            title: "Example".into(),
            root: PathBuf::from("/games/Example"),
            entry: PathBuf::from("/games/Example/game.exe"),
            runner: RunnerKind::Umu,
            command: None,
            arguments: vec!["--quick".into(), "two words".into()],
            cover: Some(PathBuf::from("/games/cover.png")),
            cover_image: None,
            profile_id: "00000000-0000-4000-8000-000000000007".into(),
            profile: PathBuf::from("/data/profiles/7"),
            needs_setup: false,
            wine_prefix: Some("default".into()),
        }
    }

    #[test]
    fn new_games_keep_the_inferred_runner_until_the_select_changes() {
        let form = EditorForm::new();
        let draft = form.draft();
        assert!(!draft.explicit_runner);
        assert_eq!(draft.runner, RunnerKind::Native);
        assert!(draft.cover.is_none());
        assert!(draft.wine_prefix.is_none());
    }

    #[test]
    fn changing_the_runner_makes_it_explicit() {
        let mut form = EditorForm::new();
        form.runner = RunnerKind::External;
        form.runner_changed = true;
        assert!(form.draft().explicit_runner);
    }

    #[test]
    fn existing_games_preserve_runner_cover_prefix_and_fields() {
        let game = sample();
        let form = EditorForm::from_game(&game);
        let draft = form.draft();
        assert_eq!(draft.title, "Example");
        assert_eq!(draft.entry, PathBuf::from("/games/Example/game.exe"));
        assert_eq!(draft.root, Some(PathBuf::from("/games/Example")));
        assert_eq!(draft.runner, RunnerKind::Umu);
        assert!(draft.explicit_runner);
        assert_eq!(draft.cover, Some(PathBuf::from("/games/cover.png")));
        assert_eq!(draft.wine_prefix.as_deref(), Some("default"));
        assert_eq!(draft.arguments, ["--quick", "two words"]);
    }

    #[test]
    fn a_non_umu_runner_drops_the_wine_prefix() {
        let mut form = EditorForm::from_game(&sample());
        form.runner = RunnerKind::Native;
        assert!(form.draft().wine_prefix.is_none());
    }

    #[test]
    fn argument_lines_preserve_empty_and_padded_lines() {
        assert!(argument_lines("").is_empty());
        assert_eq!(
            argument_lines("--one\n\n  padded  \n"),
            ["--one", "", "  padded  ", ""]
        );
    }

    #[test]
    fn path_fields_trim_and_reject_blank_values() {
        assert_eq!(path_field(""), None);
        assert_eq!(path_field("   "), None);
        assert_eq!(
            path_field(" /games/Example "),
            Some(PathBuf::from("/games/Example"))
        );
    }

    #[test]
    fn picking_an_entry_derives_the_title_and_keeps_the_path() {
        let mut form = EditorForm::new();
        apply_pick(
            &mut form,
            PathPick::Entry,
            Path::new("/games/Example/Game.sh"),
        );
        assert_eq!(form.entry, "/games/Example/Game.sh");
        assert_eq!(form.title, "Game");
    }
}
