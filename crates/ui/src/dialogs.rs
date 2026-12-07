//! Confirmation and launch-feedback cards.

use cpui::{IconName, Ui};

use gamemanager_api::Message;

use crate::app::GameManager;
use crate::editor::EditorForm;
use crate::jobs::MessageJob;

pub(crate) fn feedback_card(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(feedback) = app.launch_feedback.clone() else {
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
        app.launch_feedback = None;
    }
    if locate {
        let Some(game) = app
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
            app.launch_feedback = None;
            app.status = "That game is no longer in the library.".into();
            return;
        };
        let mut form = EditorForm::from_game(&game);
        form.recovery_missing = feedback.missing_entry.clone();
        app.editor = Some(form);
        app.launch_feedback = None;
        ui.open_dialog("editor");
    }
}

pub(crate) fn remove_component_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(component) = app.remove_component else {
        return;
    };
    if !ui.is_dialog_open("remove-component") {
        ui.open_dialog("remove-component");
    }
    let confirmed = ui
        .alert_dialog("remove-component", format!("Remove {}?", component.label()))
        .description(
            "Shared runtime files are removed. Games, profiles, saves, and Wine prefixes stay. \
             Close games that use this component first.",
        )
        .confirm("Remove component")
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Remove,
            },
            MessageJob::Component,
            "Removing component…",
        ) {
            app.remove_component = None;
        }
    } else if !ui.is_dialog_open("remove-component") {
        app.remove_component = None;
    }
}

pub(crate) fn remove_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(id) = app.remove_id else {
        return;
    };
    let Some(title) = app
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.games.iter().find(|game| game.id == id))
        .map(|game| game.title.clone())
    else {
        app.remove_id = None;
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
        app.remove_game(id);
    } else if !ui.is_dialog_open("remove") {
        app.remove_id = None;
    }
}

pub(crate) fn remove_wine_prefix_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(id) = app.remove_wine_prefix.clone() else {
        return;
    };
    if !ui.is_dialog_open("remove-wine-prefix") {
        ui.open_dialog("remove-wine-prefix");
    }
    let directory = app
        .snapshot
        .as_ref()
        .and_then(|snapshot| snapshot.wine_list.iter().find(|prefix| prefix.id == id))
        .map(|prefix| prefix.directory.display().to_string())
        .unwrap_or_else(|| "the managed Wine prefix directory".into());
    let confirmed = ui
        .alert_dialog("remove-wine-prefix", format!("Delete Wine prefix {id}?"))
        .description(format!(
            "Path: {directory}. This permanently removes the prefix registry, drive_c, and saves inside it. GameManager checks processes it started; a process started elsewhere or with a cleared environment may still be using it."
        ))
        .confirm("Delete prefix")
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::RemoveWinePrefix { id },
            MessageJob::WinePrefix,
            "Deleting Wine prefix…",
        ) {
            app.remove_wine_prefix = None;
        }
    } else if !ui.is_dialog_open("remove-wine-prefix") {
        app.remove_wine_prefix = None;
    }
}

pub(crate) fn remove_profile_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(profile_id) = app.remove_profile_id.clone() else {
        return;
    };
    if !ui.is_dialog_open("remove-profile") {
        ui.open_dialog("remove-profile");
    }
    let confirmed = ui
        .alert_dialog("remove-profile", "Delete unlinked profile?")
        .description(format!(
            "Path: {}. This permanently removes the profile folder and every save inside it.",
            app.snapshot
                .as_ref()
                .map(|snapshot| snapshot.data_root.join("profiles").join(&profile_id))
                .map_or_else(|| profile_id.clone(), |path| path.display().to_string())
        ))
        .confirm("Delete profile")
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::RemoveOrphanProfile { profile_id },
            MessageJob::Profiles,
            "Deleting profile…",
        ) {
            app.remove_profile_id = None;
        }
    } else if !ui.is_dialog_open("remove-profile") {
        app.remove_profile_id = None;
    }
}
