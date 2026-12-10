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
            if ui
                .button(cpui::t!("action-dismiss"))
                .ghost()
                .small()
                .clicked()
            {
                dismiss = true;
            }
        });
        ui.alert(&feedback.message).tone(feedback.tone);
        ui.row().w_fill().gap(8).children(|ui| {
            if let Some(log) = &feedback.log
                && ui
                    .button(cpui::t!("action-open-launch-log"))
                    .icon(IconName::FileText)
                    .outline()
                    .small()
                    .clicked()
            {
                open_log = Some(log.clone());
            }
            if feedback.missing_entry.is_some()
                && ui
                    .button(cpui::t!("action-locate-entry"))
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
        ui.toast(cpui::t!("toast-open-launch-log-failed")).danger();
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
            app.status = cpui::t!("status-game-missing").to_string();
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
        .alert_dialog(
            "remove-component",
            cpui::t!("remove-component-title", component = component.label()),
        )
        .description(cpui::t!("remove-component-description"))
        .confirm(cpui::t!("action-remove-component"))
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Remove,
            },
            MessageJob::Component,
            cpui::t!("busy-removing-component"),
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
        .alert_dialog(
            "remove",
            cpui::t!("remove-game-title", title = title.as_str()),
        )
        .description(cpui::t!("remove-game-description"))
        .confirm(cpui::t!("action-remove"))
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
        .unwrap_or_else(|| cpui::t!("fallback-prefix-directory").to_string());
    let confirmed = ui
        .alert_dialog(
            "remove-wine-prefix",
            cpui::t!("remove-prefix-title", id = id.as_str()),
        )
        .description(cpui::t!(
            "remove-prefix-description",
            directory = directory.as_str()
        ))
        .confirm(cpui::t!("action-delete-prefix"))
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::RemoveWinePrefix { id },
            MessageJob::WinePrefix,
            cpui::t!("busy-deleting-wine-prefix"),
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
        .alert_dialog("remove-profile", cpui::t!("remove-profile-title"))
        .description(cpui::t!(
            "remove-profile-description",
            path = app
                .snapshot
                .as_ref()
                .map(|snapshot| snapshot.data_root.join("profiles").join(&profile_id))
                .map_or_else(|| profile_id.clone(), |path| path.display().to_string())
        ))
        .confirm(cpui::t!("action-delete-profile"))
        .danger()
        .confirmed();
    if confirmed {
        if app.dispatch_message(
            Message::RemoveOrphanProfile { profile_id },
            MessageJob::Profiles,
            cpui::t!("busy-deleting-profile"),
        ) {
            app.remove_profile_id = None;
        }
    } else if !ui.is_dialog_open("remove-profile") {
        app.remove_profile_id = None;
    }
}
