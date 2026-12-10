//! Management pages: components, Python, profiles, maintenance, and settings.

use std::path::Path;

use cpui::{FileDialog, FileDialogOutcome, IconName, Ui};

use gamemanager_api::{Language, Level, MAX_DEPTH, Message};

use crate::app::{GameManager, ManageTab};
use crate::design::{
    CONTROL_GAP, PAGE_PADDING, ROW_GAP, ROW_PADDING_Y, SECTION_GAP, breadcrumb,
    compact_icon_button, control_icon_button, section_label, setting_row,
};
use crate::jobs::MessageJob;
use crate::locale::{self, Tr};

const LEVELS: [(Level, Tr); 5] = [
    (Level::Error, Tr("level-error")),
    (Level::Warn, Tr("level-warning")),
    (Level::Info, Tr("level-info")),
    (Level::Debug, Tr("level-debug")),
    (Level::Trace, Tr("level-trace")),
];

const LANGUAGES: [(Language, Tr); 3] = [
    (Language::System, Tr("language-system")),
    (Language::English, Tr("language-english")),
    (Language::Chinese, Tr("language-chinese")),
];

const MANAGE_PAGES: [(ManageTab, IconName, Tr, Tr); 5] = [
    (
        ManageTab::Components,
        IconName::Modules,
        Tr("manage-components-label"),
        Tr("manage-components-description"),
    ),
    (
        ManageTab::Python,
        IconName::Code,
        Tr("manage-python-label"),
        Tr("manage-python-description"),
    ),
    (
        ManageTab::Profiles,
        IconName::User,
        Tr("manage-profiles-label"),
        Tr("manage-profiles-description"),
    ),
    (
        ManageTab::Maintenance,
        IconName::Wrench,
        Tr("manage-maintenance-label"),
        Tr("manage-maintenance-description"),
    ),
    (
        ManageTab::Settings,
        IconName::Gear,
        Tr("manage-settings-label"),
        Tr("manage-settings-description"),
    ),
];

/// Shows management pages in a settings-style sidebar and breadcrumb layout.
pub(crate) fn manage(app: &mut GameManager, ui: &mut Ui<'_>) {
    let query = app.manage_search.trim().to_lowercase();
    let pages: Vec<_> = MANAGE_PAGES
        .iter()
        .filter(|(_, _, label, _)| {
            cpui::t!(label.0)
                .to_string()
                .to_lowercase()
                .contains(&query)
        })
        .collect();
    let selected = pages
        .iter()
        .find(|page| page.0 == app.manage)
        .or_else(|| pages.first())
        .map(|(tab, _, _, _)| *tab);
    if let Some(selected) = selected {
        app.manage = selected;
    }

    ui.row()
        .w_fill()
        .h_fill()
        .p(PAGE_PADDING)
        .gap(SECTION_GAP)
        .children(|ui| {
            ui.card().w(240).h_fill().children(|ui| {
                ui.text_input(&mut app.manage_search)
                    .icon(IconName::Search)
                    .placeholder(cpui::t!("manage-search-placeholder"))
                    .aria_label(cpui::t!("manage-search-placeholder"))
                    .w_fill();
                ui.column().w_fill().gap(CONTROL_GAP).children(|ui| {
                    for (tab, icon, label, _) in &pages {
                        ui.sidebar_item(&mut app.manage, *tab, *label).icon(*icon);
                    }
                });
            });
            let selected = app.manage;
            ui.column().w_fill().h_fill().gap(ROW_GAP).children(|ui| {
                if pages.is_empty() {
                    ui.card().w_fill().children(|ui| {
                        ui.text(cpui::t!("manage-no-matches")).text_sm().muted();
                    });
                } else if let Some((_, _, label, description)) =
                    MANAGE_PAGES.iter().find(|(tab, _, _, _)| *tab == selected)
                {
                    breadcrumb(ui, cpui::t!("manage-breadcrumb"), label, description);
                    ui.scroll().w_fill().h_fill().children(|ui| match selected {
                        ManageTab::Components => components(app, ui),
                        ManageTab::Python => python(app, ui),
                        ManageTab::Profiles => profiles(app, ui),
                        ManageTab::Maintenance => maintenance(app, ui),
                        ManageTab::Settings => settings(app, ui),
                    });
                } else {
                    ui.card().w_fill().children(|ui| {
                        ui.text(cpui::t!("manage-no-matches")).text_sm().muted();
                    });
                }
            });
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
                        cpui::t!("busy-starting-wine-tool"),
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

    ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
        section_label(ui, cpui::t!("section-shared-components"));
        ui.card().children(|ui| {
            ui.column().w_fill().children(|ui| {
                for (index, status) in components.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(ROW_GAP)
                        .py(ROW_PADDING_Y)
                        .children(|ui| {
                            ui.column().gap(2).w_fill().children(|ui| {
                                ui.text(status.component.label()).font_semibold();
                                ui.text(status.directory.display())
                                    .text_sm()
                                    .mono()
                                    .muted()
                                    .truncate();
                            });
                            if let Some(version) = &status.version {
                                ui.badge(cpui::t!("badge-installed", version = version.as_str()))
                                    .success();
                                if ui
                                    .button(cpui::t!(if status.component
                                        == gamemanager_api::Component::Nwjs
                                    {
                                        "action-update"
                                    } else {
                                        "action-repair"
                                    }))
                                    .small()
                                    .outline()
                                    .disabled(busy)
                                    .clicked()
                                {
                                    update = Some(status.component);
                                }
                                if ui
                                    .button(cpui::t!("action-remove"))
                                    .small()
                                    .ghost()
                                    .disabled(busy)
                                    .clicked()
                                {
                                    confirm_remove = Some(status.component);
                                }
                            } else {
                                ui.badge(cpui::t!("badge-not-installed")).warning();
                                if ui
                                    .button(cpui::t!("action-install"))
                                    .small()
                                    .primary()
                                    .disabled(busy)
                                    .clicked()
                                {
                                    install = Some(status.component);
                                }
                            }
                        });
                    if let Some(error) = &status.error {
                        ui.alert(error).danger();
                    }
                }
            });
        });

        section_label(ui, cpui::t!("section-wine-prefixes"));
        ui.card().children(|ui| {
            ui.column().w_fill().children(|ui| {
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(ROW_GAP)
                    .py(ROW_PADDING_Y)
                    .children(|ui| {
                        ui.column().gap(2).w_fill().children(|ui| {
                            ui.text(cpui::t!("label-default-prefix")).font_semibold();
                            ui.text(default_wine.directory.display())
                                .text_sm()
                                .mono()
                                .muted()
                                .truncate();
                        });
                        if default_wine.ready {
                            ui.badge(cpui::t!("badge-ready")).success();
                        } else {
                            ui.badge(cpui::t!("badge-not-ready")).warning();
                        }
                        if ui
                            .button(cpui::t!(if default_wine.ready {
                                "action-repair"
                            } else {
                                "action-create"
                            }))
                            .small()
                            .outline()
                            .disabled(busy)
                            .clicked()
                        {
                            prepare_default = true;
                        }
                        if ui
                            .button(cpui::t!("action-winecfg"))
                            .aria_label(cpui::t!("aria-configure-prefix"))
                            .tooltip(cpui::t!("aria-configure-prefix"))
                            .small()
                            .outline()
                            .disabled(busy || !default_wine.ready)
                            .clicked()
                        {
                            winecfg = Some(None);
                        }
                        if ui
                            .button(cpui::t!("action-run"))
                            .aria_label(cpui::t!("aria-run-in-prefix"))
                            .tooltip(cpui::t!("aria-run-in-prefix"))
                            .small()
                            .outline()
                            .disabled(busy || !default_wine.ready)
                            .clicked()
                        {
                            run_program = Some(None);
                        }
                    });
                for prefix in &prefixes {
                    ui.separator();
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(ROW_GAP)
                        .py(ROW_PADDING_Y)
                        .children(|ui| {
                            ui.column().gap(2).w_fill().children(|ui| {
                                ui.text(&prefix.id).font_semibold();
                                ui.text(prefix.directory.display())
                                    .text_sm()
                                    .mono()
                                    .muted()
                                    .truncate();
                            });
                            if prefix.ready {
                                ui.badge(cpui::t!("badge-ready")).success();
                            } else {
                                ui.badge(cpui::t!("badge-not-ready")).warning();
                            }
                            if ui
                                .button(cpui::t!("action-repair"))
                                .small()
                                .outline()
                                .disabled(busy)
                                .clicked()
                            {
                                prepare = Some(prefix.id.clone());
                            }
                            if ui
                                .button(cpui::t!("action-winecfg"))
                                .aria_label(cpui::t!("aria-configure-prefix"))
                                .tooltip(cpui::t!("aria-configure-prefix"))
                                .small()
                                .outline()
                                .disabled(busy || !prefix.ready)
                                .clicked()
                            {
                                winecfg = Some(Some(prefix.id.clone()));
                            }
                            if ui
                                .button(cpui::t!("action-run"))
                                .aria_label(cpui::t!("aria-run-in-prefix"))
                                .tooltip(cpui::t!("aria-run-in-prefix"))
                                .small()
                                .outline()
                                .disabled(busy || !prefix.ready)
                                .clicked()
                            {
                                run_program = Some(Some(prefix.id.clone()));
                            }
                            if ui
                                .button(cpui::t!("action-delete"))
                                .small()
                                .ghost()
                                .disabled(busy)
                                .clicked()
                            {
                                delete_prefix = Some(prefix.id.clone());
                            }
                        });
                }
                ui.separator();
                ui.row()
                    .w_fill()
                    .items_center()
                    .gap(ROW_GAP)
                    .py(ROW_PADDING_Y)
                    .children(|ui| {
                        ui.text(cpui::t!("label-new-prefix")).w_fill();
                        ui.text_input(&mut app.new_prefix)
                            .placeholder(cpui::t!("placeholder-prefix-name"))
                            .aria_label(cpui::t!("aria-new-prefix-name"))
                            .w(240);
                        if ui
                            .button(cpui::t!("action-create"))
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
    });

    if let Some(component) = install {
        app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Install,
            },
            MessageJob::Component,
            cpui::t!("busy-installing-component"),
        );
    }
    if let Some(component) = update {
        app.dispatch_message(
            Message::Component {
                component,
                action: gamemanager_api::ComponentAction::Update,
            },
            MessageJob::Component,
            cpui::t!("busy-updating-component"),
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
            cpui::t!("busy-preparing-default-prefix"),
        );
    }
    if let Some(id) = prepare {
        app.dispatch_message(
            Message::PrepareWinePrefix { id },
            MessageJob::WinePrefix,
            cpui::t!("busy-preparing-prefix"),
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
            cpui::t!("busy-starting-wine-configuration"),
        );
    }
    if let Some(prefix) = run_program {
        app.wine_tool_prefix = Some(prefix);
        ui.show_file_dialog(
            "wine-program",
            FileDialog::open_file().title(cpui::t!("dialog-choose-windows-program").to_string()),
        );
    }
    if create_prefix {
        let id = app.new_prefix.trim().to_owned();
        if let Err(error) = gamemanager_api::validate_wine_prefix_id(&id) {
            app.new_prefix_error = Some(error.to_string());
        } else if prefixes.iter().any(|prefix| prefix.id == id) {
            app.new_prefix_error = Some(cpui::t!("error-prefix-exists").to_string());
        } else {
            app.new_prefix_error = None;
            app.dispatch_message(
                Message::PrepareWinePrefix { id },
                MessageJob::WinePrefix,
                cpui::t!("busy-preparing-prefix"),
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
    ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
        section_label(ui, cpui::t!("section-runtime"));
        ui.card().children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(ROW_GAP)
                .children(|ui| {
                    ui.column().gap(2).w_fill().children(|ui| {
                        ui.text(cpui::t!("label-managed-python")).font_semibold();
                        ui.text(cpui::t!(
                            "python-version",
                            version = python.version.as_str(),
                            uv = python.uv_version.as_str()
                        ))
                        .text_sm()
                        .muted();
                        ui.text(python.directory.display())
                            .text_sm()
                            .mono()
                            .muted()
                            .truncate();
                    });
                    if python.ready {
                        ui.badge(cpui::t!("badge-ready")).success();
                    } else {
                        ui.badge(cpui::t!("badge-not-installed")).warning();
                        if ui
                            .button(cpui::t!("action-install-python"))
                            .small()
                            .primary()
                            .disabled(busy)
                            .clicked()
                        {
                            install = true;
                        }
                    }
                });
        });
    });
    if install {
        app.dispatch_message(
            Message::InstallPython,
            MessageJob::Python,
            cpui::t!("busy-installing-python"),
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
            cpui::t!("busy-reading-profiles"),
        );
        app.profiles_loading = true;
    }
    let profiles = app.profiles.clone();
    let error = app.profiles_error.clone();
    let busy = app.busy.is_some();
    let mut reload = false;
    let mut delete = None;

    ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
        ui.row().w_fill().items_center().children(|ui| {
            section_label(ui, cpui::t!("section-stored-profiles"));
            ui.spacer();
            if compact_icon_button(ui, IconName::Refresh, cpui::t!("aria-reload-profiles"))
                .ghost()
                .disabled(busy)
                .clicked()
            {
                reload = true;
            }
        });
        if let Some(error) = &error {
            ui.alert(error).danger();
        }
        let Some(profiles) = profiles else {
            ui.card().children(|ui| {
                ui.text(cpui::t!("busy-reading-profiles")).text_sm().muted();
            });
            return;
        };
        if profiles.is_empty() {
            ui.card().children(|ui| {
                ui.text(cpui::t!("profiles-empty")).text_sm().muted();
            });
            return;
        }
        let mut rows = profiles.iter().enumerate().collect::<Vec<_>>();
        rows.sort_by_key(|(_, profile)| {
            (
                profile.game_id.unwrap_or(u64::MAX),
                profile.profile_id.clone(),
            )
        });
        ui.card().children(|ui| {
            ui.column().w_fill().children(|ui| {
                for (index, (_, profile)) in rows.iter().enumerate() {
                    if index > 0 {
                        ui.separator();
                    }
                    let title = profile
                        .game_title
                        .clone()
                        .unwrap_or_else(|| cpui::t!("profile-unlinked").to_string());
                    ui.row()
                        .w_fill()
                        .items_center()
                        .gap(ROW_GAP)
                        .py(ROW_PADDING_Y)
                        .children(|ui| {
                            ui.column().gap(2).w_fill().children(|ui| {
                                ui.text(title).font_semibold();
                                ui.text(profile.directory.display())
                                    .text_sm()
                                    .mono()
                                    .muted()
                                    .truncate();
                            });
                            if profile.game_title.is_some() {
                                ui.badge(cpui::t!("badge-linked"));
                            } else {
                                ui.badge(cpui::t!("badge-unlinked"));
                            }
                            if profile.exists {
                                ui.text(format_size(profile.bytes)).text_sm().muted();
                            } else {
                                ui.badge(cpui::t!("badge-folder-unavailable")).danger();
                            }
                            if profile.game_title.is_none()
                                && profile.exists
                                && ui
                                    .button(cpui::t!("aria-delete-profile"))
                                    .aria_label(cpui::t!("aria-delete-profile"))
                                    .icon(IconName::Trash)
                                    .ghost()
                                    .small()
                                    .tooltip(cpui::t!("aria-delete-profile"))
                                    .disabled(busy)
                                    .clicked()
                            {
                                delete = Some(profile.profile_id.clone());
                            }
                        });
                }
            });
        });
    });

    if reload {
        app.profiles = None;
        app.profiles_error = None;
        app.dispatch_message(
            Message::ListProfiles,
            MessageJob::Profiles,
            cpui::t!("busy-reading-profiles"),
        );
    }
    if let Some(id) = delete {
        app.remove_profile_id = Some(id);
        ui.open_dialog("remove-profile");
    }
}

fn format_size(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes else {
        return cpui::t!("size-unavailable").to_string();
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

    ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
        section_label(ui, cpui::t!("section-data-storage"));
        ui.card().children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(ROW_GAP)
                .children(|ui| {
                    ui.column().gap(2).w_fill().children(|ui| {
                        ui.text(cpui::t!("label-data-directory")).font_semibold();
                        ui.text(data_root.display())
                            .text_sm()
                            .mono()
                            .muted()
                            .truncate();
                    });
                    if control_icon_button(
                        ui,
                        IconName::FolderOpen,
                        cpui::t!("aria-open-data-folder"),
                    )
                    .outline()
                    .clicked()
                    {
                        open_data = true;
                    }
                });
        });

        section_label(ui, cpui::t!("section-diagnostics"));
        ui.card().children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .gap(ROW_GAP)
                .children(|ui| {
                    ui.column().gap(2).w_fill().children(|ui| {
                        ui.text(cpui::t!("label-diagnostic-log")).font_semibold();
                        ui.text(log_path.display())
                            .text_sm()
                            .mono()
                            .muted()
                            .truncate();
                    });
                    if control_icon_button(ui, IconName::FileText, cpui::t!("aria-open-log"))
                        .outline()
                        .clicked()
                    {
                        open_log = true;
                    }
                    if ui
                        .button(cpui::t!("action-clear-log"))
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
        app.dispatch_message(
            Message::ClearLog,
            MessageJob::Cleared,
            cpui::t!("busy-clearing-log"),
        );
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
    let busy = app.busy.is_some();
    let effective_chrome = app.custom_title_bar;
    let mut next = preferences;
    let mut changed = false;

    ui.column().w_fill().gap(SECTION_GAP).children(|ui| {
        section_label(ui, cpui::t!("section-interface"));
        ui.card().children(|ui| {
            setting_row(
                ui,
                cpui::t!("label-language"),
                Some(cpui::t!("desc-language")),
                |ui| {
                    if ui
                        .select(&mut next.language, &LANGUAGES)
                        .aria_label(cpui::t!("label-language"))
                        .w(160)
                        .disabled(busy)
                        .changed()
                    {
                        ui.set_language(locale::tag(next.language));
                        changed = true;
                    }
                },
            );
        });

        section_label(ui, cpui::t!("section-settings-launch"));
        ui.card().children(|ui| {
            ui.column().w_fill().children(|ui| {
                setting_row(
                    ui,
                    cpui::t!("label-record-launch-output"),
                    Some(cpui::t!("desc-record-launch-output")),
                    |ui| {
                        if ui
                            .switch(&mut next.record_logs, "")
                            .aria_label(cpui::t!("label-record-launch-output"))
                            .disabled(busy)
                            .changed()
                        {
                            changed = true;
                        }
                    },
                );
                ui.separator();
                setting_row(
                    ui,
                    cpui::t!("label-log-level"),
                    Some(cpui::t!("desc-log-level")),
                    |ui| {
                        if ui
                            .select(&mut next.log_level, &LEVELS)
                            .aria_label(cpui::t!("label-log-level"))
                            .w(160)
                            .disabled(busy)
                            .changed()
                        {
                            changed = true;
                        }
                    },
                );
            });
        });

        section_label(ui, cpui::t!("section-scanning"));
        ui.card().children(|ui| {
            setting_row(
                ui,
                cpui::t!("label-default-depth"),
                Some(cpui::t!("desc-default-depth")),
                |ui| {
                    let value_width = ui.theme().control_height;
                    ui.row().items_center().gap(CONTROL_GAP).children(|ui| {
                        if control_icon_button(ui, IconName::Minus, cpui::t!("aria-decrease-depth"))
                            .ghost()
                            .disabled(next.scan.depth == 0 || busy)
                            .clicked()
                        {
                            next.scan.depth = next.scan.depth.saturating_sub(1);
                            changed = true;
                        }
                        ui.text(next.scan.depth)
                            .mono()
                            .w(value_width)
                            .text_align(cpui::Align::Center);
                        if control_icon_button(ui, IconName::Plus, cpui::t!("aria-increase-depth"))
                            .ghost()
                            .disabled(next.scan.depth >= MAX_DEPTH || busy)
                            .clicked()
                        {
                            next.scan.depth += 1;
                            changed = true;
                        }
                    });
                },
            );
        });

        section_label(ui, cpui::t!("section-window"));
        ui.card().children(|ui| {
            let description = if next.custom_title_bar == effective_chrome {
                cpui::t!("desc-title-bar-app")
            } else {
                cpui::t!("desc-title-bar-restart")
            };
            setting_row(ui, cpui::t!("label-title-bar"), Some(description), |ui| {
                if next.custom_title_bar != effective_chrome {
                    ui.badge(cpui::t!("badge-restart-to-apply")).warning();
                } else {
                    ui.badge(if effective_chrome {
                        cpui::t!("badge-app-drawn")
                    } else {
                        cpui::t!("badge-system")
                    });
                }
                if ui
                    .switch(&mut next.custom_title_bar, "")
                    .aria_label(cpui::t!("aria-draw-title-bar"))
                    .disabled(busy)
                    .changed()
                {
                    changed = true;
                }
            });
        });
    });

    if changed && app.busy.is_none() {
        app.save_preferences_with(next);
    }
}

fn open_path(path: &Path, app: &mut GameManager, ui: &mut Ui<'_>) {
    if std::process::Command::new("xdg-open")
        .arg(path)
        .spawn()
        .is_err()
    {
        app.status = cpui::t!("status-open-failed", path = path.display().to_string()).to_string();
        ui.toast(cpui::t!("toast-open-folder-failed")).danger();
    }
}
