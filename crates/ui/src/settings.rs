//! Management pages: components, Python, profiles, maintenance, and settings.

use std::path::Path;

use cpui::{FileDialog, FileDialogOutcome, Ui};

use gamemanager_api::{Level, MAX_DEPTH, Message};

use crate::app::{GameManager, MANAGE_TABS, ManageTab};
use crate::jobs::MessageJob;

const LEVELS: [(Level, &str); 5] = [
    (Level::Error, "Error"),
    (Level::Warn, "Warning"),
    (Level::Info, "Info"),
    (Level::Debug, "Debug"),
    (Level::Trace, "Trace"),
];

/// Shows the management view with its page tabs.
pub(crate) fn manage(app: &mut GameManager, ui: &mut Ui<'_>) {
    ui.column().w_fill().h_fill().p(16).gap(12).children(|ui| {
        ui.tabs(&mut app.manage, &MANAGE_TABS).line();
        match app.manage {
            ManageTab::Components => components(app, ui),
            ManageTab::Python => python(app, ui),
            ManageTab::Profiles => profiles(app, ui),
            ManageTab::Maintenance => maintenance(app, ui),
            ManageTab::Settings => settings(app, ui),
        };
    });
}

fn components(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(snapshot) = app.snapshot.as_ref() else {
        return;
    };
    let components = snapshot.components.clone();
    let prefixes = snapshot.wine_list.clone();
    let default_wine = snapshot.wine.clone();
    let busy = app.busy.is_some();
    let mut install = None;
    let mut update = None;
    let mut confirm_remove = None;
    let mut prepare_default = false;
    let mut prepare = None;
    let mut delete_prefix = None;
    let mut create_prefix = false;
    let mut winecfg = None;
    let mut run_program = None;

    if app.wine_tool_prefix.is_some() {
        match ui.file_dialog_outcome("wine-program") {
            Some(FileDialogOutcome::Chosen(paths)) => {
                let prefix = app.wine_tool_prefix.take();
                if let Some(program) = paths.first() {
                    app.dispatch_message(
                        Message::RunWineTool {
                            id: prefix.flatten(),
                            program: Some(program.clone()),
                        },
                        MessageJob::WineTool,
                        "Starting Wine tool…",
                    );
                }
            }
            Some(FileDialogOutcome::Cancelled | FileDialogOutcome::Unavailable) => {
                app.wine_tool_prefix = None;
            }
            Some(_) => app.wine_tool_prefix = None,
            None => {}
        }
    }

    ui.column().w_fill().gap(12).children(|ui| {
        ui.heading("Shared components");
        for status in &components {
            ui.card().children(|ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(status.component.label()).font_semibold().w_fill();
                    if let Some(version) = &status.version {
                        ui.badge(format!("Installed · {version}"));
                    } else {
                        ui.badge("Not installed");
                    }
                });
                if let Some(error) = &status.error {
                    ui.alert(error).danger();
                }
                ui.row().w_fill().gap(6).children(|ui| {
                    if status.version.is_some() {
                        if ui
                            .button(if status.component == gamemanager_api::Component::Nwjs {
                                "Update"
                            } else {
                                "Repair"
                            })
                            .small()
                            .outline()
                            .disabled(busy)
                            .clicked()
                        {
                            update = Some(status.component);
                        }
                        if ui
                            .button("Remove")
                            .small()
                            .ghost()
                            .danger()
                            .disabled(busy)
                            .clicked()
                        {
                            confirm_remove = Some(status.component);
                        }
                    } else if ui
                        .button("Install")
                        .small()
                        .primary()
                        .disabled(busy)
                        .clicked()
                    {
                        install = Some(status.component);
                    }
                });
            });
        }

        ui.heading("Wine prefixes");
        ui.card().children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text("Default prefix").font_semibold().w_fill();
                if default_wine.ready {
                    ui.badge("Ready");
                } else {
                    ui.badge("Not ready");
                }
                if ui
                    .button(if default_wine.ready {
                        "Repair"
                    } else {
                        "Create"
                    })
                    .small()
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    prepare_default = true;
                }
                if ui
                    .button("Winecfg")
                    .small()
                    .outline()
                    .disabled(busy || !default_wine.ready)
                    .clicked()
                {
                    winecfg = Some(None);
                }
                if ui
                    .button("Run program…")
                    .small()
                    .outline()
                    .disabled(busy || !default_wine.ready)
                    .clicked()
                {
                    run_program = Some(None);
                }
            });
        });
        for prefix in &prefixes {
            ui.card().children(|ui| {
                ui.text(&prefix.id).font_semibold();
                ui.text(prefix.directory.display())
                    .mono()
                    .muted()
                    .truncate();
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    if prefix.ready {
                        ui.badge("Ready");
                    } else {
                        ui.badge("Not ready");
                    }
                    if ui
                        .button("Repair")
                        .small()
                        .outline()
                        .disabled(busy)
                        .clicked()
                    {
                        prepare = Some(prefix.id.clone());
                    }
                    if ui
                        .button("Winecfg")
                        .small()
                        .outline()
                        .disabled(busy || !prefix.ready)
                        .clicked()
                    {
                        winecfg = Some(Some(prefix.id.clone()));
                    }
                    if ui
                        .button("Run program…")
                        .small()
                        .outline()
                        .disabled(busy || !prefix.ready)
                        .clicked()
                    {
                        run_program = Some(Some(prefix.id.clone()));
                    }
                    if ui
                        .button("Delete")
                        .small()
                        .ghost()
                        .danger()
                        .disabled(busy)
                        .clicked()
                    {
                        delete_prefix = Some(prefix.id.clone());
                    }
                });
            });
        }
        ui.card().children(|ui| {
            ui.text("New Wine prefix").font_semibold();
            ui.row().w_fill().gap(6).children(|ui| {
                ui.text_input(&mut app.new_prefix)
                    .placeholder("lowercase-name")
                    .w_fill();
                if ui
                    .button("Create")
                    .small()
                    .primary()
                    .disabled(busy || app.new_prefix.trim().is_empty())
                    .clicked()
                {
                    create_prefix = true;
                }
            });
            if let Some(error) = &app.new_prefix_error {
                ui.alert(error).danger();
            }
        });
    });

    if let Some(component) = install {
        app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Install,
            },
            MessageJob::Component,
            "Installing component…",
        );
    }
    if let Some(component) = update {
        app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Update,
            },
            MessageJob::Component,
            "Updating component…",
        );
    }
    if let Some(component) = confirm_remove {
        app.remove_component = Some(component);
        ui.open_dialog("remove-component");
    }
    if prepare_default {
        app.dispatch_message(
            Message::PrepareWine,
            MessageJob::WinePrefix,
            "Preparing default Wine prefix…",
        );
    }
    if let Some(id) = prepare {
        app.dispatch_message(
            Message::PrepareWinePrefix { id },
            MessageJob::WinePrefix,
            "Preparing Wine prefix…",
        );
    }
    if let Some(id) = delete_prefix {
        app.remove_wine_prefix = Some(id);
        ui.open_dialog("remove-wine-prefix");
    }
    if let Some(prefix) = winecfg {
        app.dispatch_message(
            Message::RunWineTool {
                id: prefix,
                program: None,
            },
            MessageJob::WineTool,
            "Starting Wine configuration…",
        );
    }
    if let Some(prefix) = run_program {
        app.wine_tool_prefix = Some(prefix);
        ui.show_file_dialog(
            "wine-program",
            FileDialog::open_file().title("Choose a Windows program"),
        );
    }
    if create_prefix {
        let id = app.new_prefix.trim().to_owned();
        if let Err(error) = gamemanager_api::validate_wine_prefix_id(&id) {
            app.new_prefix_error = Some(error.to_string());
        } else if prefixes.iter().any(|prefix| prefix.id == id) {
            app.new_prefix_error = Some("A prefix with this name already exists.".into());
        } else {
            app.new_prefix_error = None;
            app.dispatch_message(
                Message::PrepareWinePrefix { id },
                MessageJob::WinePrefix,
                "Preparing Wine prefix…",
            );
        }
    }
}

fn python(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(snapshot) = app.snapshot.as_ref() else {
        return;
    };
    let python = snapshot.python.clone();
    let busy = app.busy.is_some();
    let mut install = false;
    ui.card().children(|ui| {
        ui.heading("Managed Python");
        ui.text(format!(
            "Python {} · uv {}",
            python.version, python.uv_version
        ))
        .muted();
        if python.ready {
            ui.badge("Ready");
        } else {
            ui.badge("Not installed");
        }
        if ui
            .button("Install Python")
            .small()
            .primary()
            .disabled(busy || python.ready)
            .clicked()
        {
            install = true;
        }
    });
    if install {
        app.dispatch_message(
            Message::InstallPython,
            MessageJob::Python,
            "Installing Python…",
        );
    }
}

fn profiles(app: &mut GameManager, ui: &mut Ui<'_>) {
    if app.profiles.is_none()
        && !app.profiles_loading
        && app.profiles_error.is_none()
        && app.busy.is_none()
    {
        app.dispatch_message(
            Message::ListProfiles,
            MessageJob::Profiles,
            "Reading profiles…",
        );
        app.profiles_loading = true;
    }
    let profiles = app.profiles.clone();
    let error = app.profiles_error.clone();
    let busy = app.busy.is_some();
    let mut reload = false;
    let mut delete = None;

    ui.column().w_fill().gap(12).children(|ui| {
        ui.heading("Profiles");
        if let Some(error) = error {
            ui.alert(error).danger();
        }
        if ui
            .button("Reload profiles")
            .small()
            .outline()
            .disabled(busy)
            .clicked()
        {
            reload = true;
        }
        let Some(profiles) = profiles else {
            ui.text("Reading profiles…").muted();
            return;
        };
        if profiles.is_empty() {
            ui.text("No profiles yet.").muted();
            return;
        }
        let mut rows = profiles.iter().enumerate().collect::<Vec<_>>();
        rows.sort_by_key(|(_, profile)| profile.id);
        for (_, profile) in rows {
            let title = profile
                .game_title
                .clone()
                .unwrap_or_else(|| format!("Profile {}", profile.id));
            ui.card().children(|ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(title).font_semibold().w_fill();
                    if profile.game_title.is_some() {
                        ui.badge("Linked");
                    } else {
                        ui.badge("Unlinked");
                    }
                    if profile.exists {
                        ui.text(format_size(profile.bytes)).muted();
                    } else {
                        ui.badge("Folder unavailable");
                    }
                    if profile.game_title.is_none()
                        && profile.exists
                        && ui
                            .button("Delete")
                            .small()
                            .danger()
                            .disabled(busy)
                            .clicked()
                    {
                        delete = Some(profile.id);
                    }
                });
            });
        }
    });

    if reload {
        app.profiles = None;
        app.profiles_error = None;
        app.dispatch_message(
            Message::ListProfiles,
            MessageJob::Profiles,
            "Reading profiles…",
        );
    }
    if let Some(id) = delete {
        app.remove_profile_id = Some(id);
        ui.open_dialog("remove-profile");
    }
}

fn format_size(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return "Size unavailable".into();
    };
    const UNITS: [&str; 4] = ["B", "KiB", "MiB", "GiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn maintenance(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(snapshot) = app.snapshot.as_ref() else {
        return;
    };
    let data_root = snapshot.data_root.clone();
    let log_path = snapshot.log_path.clone();
    let busy = app.busy.is_some();
    let mut open_data = false;
    let mut open_log = false;
    let mut clear_log = false;

    ui.column().w_fill().gap(12).children(|ui| {
        ui.heading("Maintenance");
        ui.card().children(|ui| {
            ui.text("Data directory").font_semibold();
            ui.text(data_root.display()).mono().truncate();
            if ui.button("Open data folder").small().outline().clicked() {
                open_data = true;
            }
            ui.separator();
            ui.text("Diagnostic log").font_semibold();
            ui.text(log_path.display()).mono().truncate();
            ui.row().w_fill().gap(6).children(|ui| {
                if ui.button("Open log").small().outline().clicked() {
                    open_log = true;
                }
                if ui
                    .button("Clear log")
                    .small()
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    clear_log = true;
                }
            });
        });
    });

    if open_data {
        open_path(&data_root, app, ui);
    }
    if open_log {
        open_path(&log_path, app, ui);
    }
    if clear_log {
        app.dispatch_message(Message::ClearLog, MessageJob::Cleared, "Clearing log…");
    }
}

fn settings(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(preferences) = app
        .snapshot
        .as_ref()
        .map(|snapshot| snapshot.preferences.clone())
    else {
        return;
    };
    let mut next = preferences;
    let mut changed = false;

    ui.card().children(|ui| {
        ui.heading("Settings");
        if ui
            .switch(&mut next.record_logs, "Record launch output")
            .disabled(app.busy.is_some())
            .changed()
        {
            changed = true;
        }
        if ui
            .select(&mut next.log_level, &LEVELS)
            .disabled(app.busy.is_some())
            .changed()
        {
            changed = true;
        }
        ui.row().w_fill().items_center().gap(6).children(|ui| {
            ui.text("Scan depth").w_fill();
            if ui
                .button("−")
                .small()
                .outline()
                .disabled(next.scan.depth == 0 || app.busy.is_some())
                .clicked()
            {
                next.scan.depth = next.scan.depth.saturating_sub(1);
                changed = true;
            }
            ui.text(next.scan.depth);
            if ui
                .button("+")
                .small()
                .outline()
                .disabled(next.scan.depth >= MAX_DEPTH || app.busy.is_some())
                .clicked()
            {
                next.scan.depth += 1;
                changed = true;
            }
        });
        ui.text("Scan exclusions and appearance are restored with the scan page.")
            .muted();
    });

    if changed && app.busy.is_none() {
        app.dispatch_message(
            Message::SavePreferences(next),
            MessageJob::Preferences,
            "Saving preferences…",
        );
    }
}

fn open_path(path: &Path, app: &mut GameManager, ui: &mut Ui<'_>) {
    if std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .is_err()
    {
        app.status = format!("Could not open {}", path.display());
        ui.toast("Could not open the folder").danger();
    }
}
