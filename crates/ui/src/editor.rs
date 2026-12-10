//! Add/Edit dialog and its draft state.

use std::path::{Path, PathBuf};

use cpui::{FileDialog, IconName, Ui};

use gamemanager_api::{GameDraft, GameSummary, RunnerKind};

use crate::app::GameManager;
use crate::design::{
    CONTROL_GAP, ROW_GAP, SECTION_GAP, control_icon_button, field_row, section_label,
};
use crate::locale::Tr;

/// Which path a file dialog fills.
#[derive(Clone, Copy)]
pub(crate) enum PathPick {
    Entry,
    Root,
    Cover,
    Command,
}

/// Tallest scrolling body in the editor, so a large window does not turn the
/// dialog into a full-height form.
const DIALOG_BODY_MAX: f32 = 460.0;
/// Fixed part of the dialog chrome: padding, gaps and the title line. The
/// footer and header text scale with CPUI's control height, which is added
/// separately so Save stays on screen at 720×520 and at larger text scales.
const DIALOG_CHROME_BASE: f32 = 126.0;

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
    let mut prefix_options: Vec<(String, String)> =
        vec![(String::new(), cpui::t!("prefix-default").to_string())];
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
        .title(if is_new {
            cpui::t!("editor-add-title")
        } else {
            cpui::t!("editor-settings-title")
        })
        .children(|ui| {
            let chrome = ui.theme().control_height * 2.0 + DIALOG_CHROME_BASE;
            let body_max = (ui.window_size().1 - chrome).clamp(160.0, DIALOG_BODY_MAX);
            ui.scroll().max_h(body_max).w_fill().children(|ui| {
                ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
                    if let Some(missing) = &form.recovery_missing {
                        ui.alert(cpui::t!(
                            "editor-entry-missing",
                            path = missing.display().to_string()
                        ))
                        .warning();
                    }
                    section_label(ui, cpui::t!("section-identity"));
                    ui.card().children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            field_row(ui, cpui::t!("field-title"), None::<&str>, |ui| {
                                ui.text_input(&mut form.title)
                                    .placeholder(cpui::t!("field-title-placeholder"))
                                    .aria_label(cpui::t!("field-title"))
                                    .w_fill()
                                    .autofocus()
                                    .disabled(busy);
                            });
                            ui.separator();
                            field_row(
                                ui,
                                cpui::t!("field-entry"),
                                Some(cpui::t!("desc-entry")),
                                |ui| {
                                    let (changed, chose_entry) = path_picker_control(
                                        ui,
                                        &mut form.entry,
                                        cpui::t!("placeholder-entry-path"),
                                        cpui::t!("field-entry"),
                                        cpui::t!("action-choose-entry"),
                                        IconName::FileOpen,
                                        busy,
                                    );
                                    if changed && form.title.trim().is_empty() {
                                        form.title = GameSummary::title_for(Path::new(&form.entry));
                                    }
                                    if chose_entry {
                                        pick = Some(PathPick::Entry);
                                    }
                                },
                            );
                            ui.separator();
                            field_row(
                                ui,
                                cpui::t!("field-working-directory"),
                                Some(cpui::t!("desc-working-directory")),
                                |ui| {
                                    let (_, chose_root) = path_picker_control(
                                        ui,
                                        &mut form.root,
                                        cpui::t!("placeholder-optional"),
                                        cpui::t!("field-working-directory"),
                                        cpui::t!("action-choose-working-directory"),
                                        IconName::FolderOpen,
                                        busy,
                                    );
                                    if chose_root {
                                        pick = Some(PathPick::Root);
                                    }
                                },
                            );
                            ui.separator();
                            field_row(
                                ui,
                                cpui::t!("field-cover"),
                                Some(cpui::t!("desc-cover")),
                                |ui| {
                                    let (_, chose_cover) = path_picker_control(
                                        ui,
                                        &mut form.cover_text,
                                        cpui::t!("placeholder-cover"),
                                        cpui::t!("field-cover"),
                                        cpui::t!("action-choose-cover"),
                                        IconName::FileOpen,
                                        busy,
                                    );
                                    if chose_cover {
                                        pick = Some(PathPick::Cover);
                                    }
                                },
                            );
                        });
                    });

                    section_label(ui, cpui::t!("section-launch"));
                    ui.card().children(|ui| {
                        ui.column().w_fill().children(|ui| {
                            field_row(
                                ui,
                                cpui::t!("field-runner"),
                                (!form.runner_changed && form.id.is_none())
                                    .then_some(cpui::t!("desc-runner")),
                                |ui| {
                                    if ui
                                        .select(&mut form.runner, &RUNNERS)
                                        .aria_label(cpui::t!("field-runner"))
                                        .w_fill()
                                        .disabled(busy)
                                        .changed()
                                    {
                                        form.runner_changed = true;
                                    }
                                },
                            );
                            if form.runner == RunnerKind::Umu {
                                ui.separator();
                                field_row(
                                    ui,
                                    cpui::t!("field-wine-prefix"),
                                    Some(cpui::t!("desc-wine-prefix")),
                                    |ui| {
                                        ui.select(&mut selected_prefix, &prefix_options)
                                            .aria_label(cpui::t!("field-wine-prefix"))
                                            .w_fill()
                                            .disabled(busy);
                                    },
                                );
                            }
                            if form.runner == RunnerKind::External {
                                ui.separator();
                                field_row(
                                    ui,
                                    cpui::t!("field-external-command"),
                                    Some(cpui::t!("desc-external-command")),
                                    |ui| {
                                        let (_, chose_command) = path_picker_control(
                                            ui,
                                            &mut form.command,
                                            cpui::t!("placeholder-external-command"),
                                            cpui::t!("field-external-command"),
                                            cpui::t!("action-choose-external-command"),
                                            IconName::FileOpen,
                                            busy,
                                        );
                                        if chose_command {
                                            pick = Some(PathPick::Command);
                                        }
                                    },
                                );
                            }
                            ui.separator();
                            field_row(
                                ui,
                                cpui::t!("field-arguments"),
                                Some(cpui::t!("desc-arguments")),
                                |ui| {
                                    ui.text_input(&mut form.arguments)
                                        .placeholder(cpui::t!("placeholder-arguments"))
                                        .aria_label(cpui::t!("field-arguments"))
                                        .multiline(3)
                                        .w_fill()
                                        .disabled(busy);
                                },
                            );
                        });
                    });

                    if let Some(profile) = &form.profile {
                        let exists = profile.is_dir();
                        section_label(ui, cpui::t!("section-storage"));
                        ui.card().children(|ui| {
                            field_row(
                                ui,
                                cpui::t!("field-profile"),
                                Some(if exists {
                                    cpui::t!("desc-profile-exists")
                                } else {
                                    cpui::t!("desc-profile-missing")
                                }),
                                |ui| {
                                    ui.row().w_fill().items_center().gap(CONTROL_GAP).children(
                                        |ui| {
                                            ui.text(profile.display())
                                                .mono()
                                                .text_sm()
                                                .muted()
                                                .truncate()
                                                .w_fill();
                                            if control_icon_button(
                                                ui,
                                                IconName::FolderOpen,
                                                cpui::t!("action-open-profile-folder"),
                                            )
                                            .outline()
                                            .disabled(!exists || busy)
                                            .clicked()
                                            {
                                                open_profile = true;
                                            }
                                        },
                                    );
                                },
                            );
                        });
                    }

                    if !is_new {
                        section_label(ui, cpui::t!("section-maintenance"));
                        ui.card().children(|ui| {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(ROW_GAP)
                                .children(|ui| {
                                    if control_icon_button(
                                        ui,
                                        IconName::FileText,
                                        cpui::t!("action-open-launch-log"),
                                    )
                                    .outline()
                                    .clicked()
                                    {
                                        open_log = true;
                                    }
                                    ui.spacer();
                                    if ui
                                        .button(cpui::t!("action-remove-from-library"))
                                        .ghost()
                                        .icon(IconName::Trash)
                                        .tooltip(cpui::t!("tooltip-remove-from-library"))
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
            ui.row().w_fill().justify_end().gap(ROW_GAP).children(|ui| {
                if ui
                    .button(cpui::t!("action-cancel"))
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    cancel = true;
                }
                let can_save = !form.title.trim().is_empty() && !form.entry.trim().is_empty();
                if ui
                    .button(cpui::t!("action-save"))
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
        ui.toast(cpui::t!("toast-open-profile-failed")).danger();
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

/// Draws one editor path field and its named browse action.
fn path_picker_control(
    ui: &mut Ui<'_>,
    value: &mut String,
    placeholder: impl std::fmt::Display,
    field_name: impl std::fmt::Display,
    action_name: impl std::fmt::Display,
    icon: IconName,
    busy: bool,
) -> (bool, bool) {
    let placeholder = placeholder.to_string();
    let field_name = field_name.to_string();
    let action_name = action_name.to_string();
    let mut changed = false;
    let mut picked = false;
    ui.row()
        .w_fill()
        .items_center()
        .gap(CONTROL_GAP)
        .children(|ui| {
            changed = ui
                .text_input(value)
                .placeholder(&placeholder)
                .aria_label(&field_name)
                .w_fill()
                .disabled(busy)
                .changed();
            picked = control_icon_button(ui, icon, &action_name)
                .outline()
                .disabled(busy)
                .clicked();
        });
    (changed, picked)
}

fn dialog_for(pick: PathPick) -> FileDialog {
    match pick {
        PathPick::Root => {
            FileDialog::open_folder().title(cpui::t!("action-choose-working-directory").to_string())
        }
        PathPick::Entry => {
            FileDialog::open_file().title(cpui::t!("action-choose-entry").to_string())
        }
        PathPick::Cover => FileDialog::open_file()
            .title(cpui::t!("action-choose-cover").to_string())
            .filter(
                cpui::t!("filter-images-and-icons").to_string(),
                &["png", "jpg", "jpeg", "webp", "ico", "exe"],
            ),
        PathPick::Command => {
            FileDialog::open_file().title(cpui::t!("action-choose-external-command").to_string())
        }
    }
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

const RUNNERS: [(RunnerKind, Tr); 4] = [
    (RunnerKind::Native, Tr("runner-native")),
    (RunnerKind::Nwjs, Tr("runner-nwjs")),
    (RunnerKind::Umu, Tr("runner-umu")),
    (RunnerKind::External, Tr("runner-external")),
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
