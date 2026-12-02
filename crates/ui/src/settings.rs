//! Settings dialog: general preferences, components, Python, profiles, and maintenance.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{Icon, Sizable as _, StyledExt as _};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, IntoElement, ParentElement as _, Styled as _, Window, px,
};

use gamemanager_api::{
    DesignSystem, Level, LibrarySort, LibraryView, ProfileSummary, RunnerKind, ScanOptions,
    ThemePreference,
};
use gamemanager_ui_components::composition::scroll_area;
use gamemanager_ui_components::form_controls::NativeSelect;
use gamemanager_ui_components::selection::Switch;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, SectionHeader, Spinner, Tone, badge, empty_state, hint, icon_tile, info_callout,
    setting_row as row, settings_group as group,
};

use super::components::components_content;
use super::controls::path_field;
use super::paths::{DATA_ROOT, LIBRARY_FILE, LOG_FILE, PROFILES, RUNTIMES};
use super::python::python_content;
use super::scan::{depth_stepper, exclusions_editor, step_depth};
use super::shell::{Desktop, SettingsTab, palette_for};

pub(super) fn settings_content(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    window: &mut Window,
) -> AnyElement {
    let content = match app.settings_tab {
        SettingsTab::General => general_tab(app, view, theme),
        SettingsTab::Components => components_content(app, view, theme),
        SettingsTab::Python => python_content(app, view, theme),
        SettingsTab::Profiles => profiles_tab(app, view, theme),
        SettingsTab::Maintenance => maintenance_tab(app, view, theme),
    };
    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(tab_bar(app, view, theme))
        .child(
            scroll_area("settings-scroll")
                .max_h(px(
                    (window.viewport_size().height.as_f32() - 292.0).max(180.0)
                ))
                .child(content),
        )
        .into_any_element()
}

fn tab_bar(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let tabs = [
        (SettingsTab::General, IconName::Settings2, "General"),
        (SettingsTab::Components, IconName::Component, "Components"),
        (SettingsTab::Python, IconName::Terminal, "Python"),
        (SettingsTab::Profiles, IconName::FolderLock, "Profiles"),
        (SettingsTab::Maintenance, IconName::Wrench, "Maintenance"),
    ];
    let mut bar = gpui::div()
        .h_flex()
        .flex_wrap()
        .w_full()
        .gap(px(2.0))
        .p(px(3.0))
        .rounded(px(theme.radius.control))
        .border_1()
        .border_color(theme.color.border_subtle.hsla())
        .bg(theme.color.surface_alt.hsla());
    for (index, (tab, icon, label)) in tabs.into_iter().enumerate() {
        let entity = view.clone();
        bar = bar.child(
            AppButton::new(("settings-tab", index))
                .label(label)
                .icon(icon)
                .small()
                .selected(app.settings_tab == tab)
                .when(app.settings_tab == tab, |button| button.secondary())
                .when(app.settings_tab != tab, |button| button.ghost())
                .disabled(app.busy())
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.select_settings_tab(tab, window, cx);
                    });
                }),
        );
    }
    bar.into_any_element()
}

fn general_tab(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let busy = app.busy();
    let preferences = &app.preferences;

    let theme_entity = view.clone();
    let themes = NativeSelect::new("color-theme")
        .items(ThemePreference::ALL.map(|choice| palette_for(choice).label()))
        .value(palette_for(preferences.theme).label())
        .accessibility_label("Color theme")
        .disabled(busy)
        .on_select(move |index, window, cx| {
            if let Some(&choice) = ThemePreference::ALL.get(index) {
                theme_entity.update(cx, |this, cx| this.set_theme(choice, window, cx));
            }
        });

    let style_entity = view.clone();
    let styles = NativeSelect::new("control-style")
        .items(DesignSystem::ALL.map(DesignSystem::label))
        .value(preferences.style.label())
        .accessibility_label("Control style")
        .disabled(busy)
        .on_select(move |index, window, cx| {
            if let Some(&choice) = DesignSystem::ALL.get(index) {
                style_entity.update(cx, |this, cx| this.set_style(choice, window, cx));
            }
        });

    let mut views = gpui::div().h_flex().gap(px(3.0));
    for (index, (label, icon, choice)) in [
        ("Cards", IconName::LayoutGrid, LibraryView::Cards),
        ("List", IconName::List, LibraryView::List),
    ]
    .into_iter()
    .enumerate()
    {
        let entity = view.clone();
        let selected = preferences.view == choice;
        views = views.child(
            AppButton::new(("view-mode", index))
                .label(label)
                .icon(icon)
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| this.set_view(choice, window, cx));
                }),
        );
    }

    let mut sorts = gpui::div().h_flex().gap(px(3.0));
    for (index, (label, order)) in [
        ("Title", LibrarySort::Title),
        ("Recent", LibrarySort::Added),
        ("Runner", LibrarySort::Runner),
    ]
    .into_iter()
    .enumerate()
    {
        let entity = view.clone();
        let selected = preferences.sort == order;
        sorts = sorts.child(
            AppButton::new(("sort", index))
                .label(label)
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        let mut preferences = this.preferences.clone();
                        preferences.sort = order;
                        this.save_preferences(preferences, window, cx);
                    });
                }),
        );
    }

    let compact_entity = view.clone();
    let compact = preferences.compact_grid;
    let compact_switch = Switch::new("compact-grid")
        .checked(compact)
        .accessibility_label("Use compact covers")
        .disabled(busy)
        .on_change(move |checked, window, cx| {
            compact_entity.update(cx, |this, cx| {
                this.set_compact_grid(*checked, window, cx);
            });
        });

    let appearance = group(
        theme,
        "Appearance",
        [
            row(theme, "Color theme", None::<&str>, themes),
            row(theme, "Control style", None::<&str>, styles),
            row(theme, "Library view", Some("Cards or list"), views),
            row(
                theme,
                "Compact covers",
                Some("Use smaller cards"),
                compact_switch,
            ),
            row(theme, "Default sort", Some("Library ordering"), sorts),
        ],
    );

    let depth_entity = view.clone();
    let depth = depth_stepper(
        theme,
        "settings-depth",
        preferences.scan.depth,
        busy,
        "scan depth",
        move |step, window, cx| {
            depth_entity.update(cx, |this, cx| {
                let mut preferences = this.preferences.clone();
                preferences.scan.depth = step_depth(preferences.scan.depth, step);
                this.save_preferences(preferences, window, cx);
            });
        },
    );

    let mut preferred = gpui::div().h_flex().gap(px(3.0));
    for (index, kind) in [RunnerKind::Native, RunnerKind::Nwjs, RunnerKind::Umu]
        .into_iter()
        .enumerate()
    {
        let entity = view.clone();
        let selected = preferences.scan.preferred == kind;
        preferred = preferred.child(
            AppButton::new(("preferred", index))
                .label(kind.label())
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        let mut preferences = this.preferences.clone();
                        preferences.scan.preferred = kind;
                        this.save_preferences(preferences, window, cx);
                    });
                }),
        );
    }

    let exclusion_count = preferences.scan.exclude.len();
    let exclusion_badge = if exclusion_count == 1 {
        "1 rule".to_owned()
    } else {
        format!("{exclusion_count} rules")
    };
    let add_exclusion_entity = view.clone();
    let remove_exclusion_entity = view.clone();
    let reset_rules_entity = view.clone();
    let exclusions = exclusions_editor(
        theme,
        "settings-exclusions",
        &preferences.scan.exclude,
        &app.settings_exclusion,
        busy,
        Some(
            gpui::div()
                .h_flex()
                .items_center()
                .gap(px(6.0))
                .child(badge(theme, Tone::Neutral, exclusion_badge))
                .child(
                    AppButton::new("scan-exclusions-reset")
                        .label("Reset rules")
                        .icon(IconName::RefreshCw)
                        .small()
                        .ghost()
                        .tooltip("Replace the rules with the built-in list")
                        .disabled(busy)
                        .on_click(move |_, window, cx| {
                            reset_rules_entity.update(cx, |this, cx| {
                                this.reset_settings_exclusions(window, cx);
                            });
                        }),
                )
                .into_any_element(),
        ),
        move |window, cx| {
            add_exclusion_entity.update(cx, |this, cx| {
                this.add_settings_exclusion(window, cx);
            });
        },
        move |index, window, cx| {
            remove_exclusion_entity.update(cx, |this, cx| {
                this.remove_settings_exclusion(index, window, cx);
            });
        },
    );

    let reset_scan = view.clone();
    let scanning = group(
        theme,
        "Scanning",
        [
            row(theme, "Depth", Some("Folder levels"), depth),
            row(
                theme,
                "Preferred entry",
                Some("Ranks alternatives"),
                preferred,
            ),
            gpui::div()
                .w_full()
                .px(px(theme.space.md))
                .py(theme.row_padding_y)
                .child(exclusions)
                .into_any_element(),
            row(
                theme,
                "Scan defaults",
                Some("Depth, preferred entry, exclusions"),
                AppButton::new("scan-defaults-reset")
                    .label("Restore built-in")
                    .icon(IconName::RefreshCw)
                    .small()
                    .outline()
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        reset_scan.update(cx, |this, cx| {
                            let mut preferences = this.preferences.clone();
                            preferences.scan = ScanOptions::default();
                            this.save_preferences(preferences, window, cx);
                        });
                    }),
            ),
        ],
    );

    let logs_entity = view.clone();
    let logs = Switch::new("record-logs")
        .checked(preferences.record_logs)
        .accessibility_label("Record launch output")
        .disabled(busy)
        .on_change(move |checked, window, cx| {
            logs_entity.update(cx, |this, cx| {
                this.set_record_logs(*checked, window, cx);
            });
        });
    let runner = group(
        theme,
        "Runner output",
        [row(
            theme,
            "Record launch output",
            Some("Append runner output and launch diagnostics to each game's launch.log"),
            logs,
        )],
    );

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(appearance)
        .child(scanning)
        .child(runner)
        .into_any_element()
}

fn profiles_tab(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let mut page = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(profiles_header(app, view, theme));
    let error = app.profiles.error.clone();

    if app.profiles.pending && !app.profiles.loaded {
        return page.child(profiles_loading(theme)).into_any_element();
    }
    if let Some(error) = error {
        page = page.child(profiles_error(theme, app, view, error));
        if !app.profiles.loaded {
            return page.into_any_element();
        }
    }
    if !app.profiles.loaded {
        return page
            .child(empty_state(
                theme,
                IconName::FolderLock,
                "Profiles not loaded",
                "Reload to read the game profiles stored in your data directory.",
                Some(
                    reload_profiles_button(app, view, "profiles-reload-idle", "Reload")
                        .into_any_element(),
                ),
            ))
            .into_any_element();
    }
    if app.profiles.items.is_empty() {
        return page
            .child(empty_state(
                theme,
                IconName::FolderLock,
                "No profiles yet",
                "Game profiles, including folders left after removal, will appear here.",
                Some(
                    reload_profiles_button(app, view, "profiles-reload-empty", "Reload")
                        .into_any_element(),
                ),
            ))
            .into_any_element();
    }

    let active: Vec<_> = app
        .profiles
        .items
        .iter()
        .filter(|profile| profile.game_title.is_some())
        .collect();
    let unused: Vec<_> = app
        .profiles
        .items
        .iter()
        .filter(|profile| profile.game_title.is_none())
        .collect();
    let active_total = active.len();
    let unused_total = unused.len();
    let mut active_rows = Vec::new();
    if active.is_empty() {
        active_rows.push(profile_empty_row(theme, "No profiles are linked to games."));
    } else {
        for profile in active {
            active_rows.push(profile_row(app, view, theme, profile));
        }
    }
    let mut unused_rows = Vec::new();
    if unused.is_empty() {
        unused_rows.push(profile_empty_row(
            theme,
            "No unlinked profiles. Removing a game leaves its profile here.",
        ));
    } else {
        for profile in unused {
            unused_rows.push(profile_row(app, view, theme, profile));
        }
    }

    let mut summary = gpui::div()
        .h_flex()
        .flex_wrap()
        .w_full()
        .items_center()
        .gap(px(6.0))
        .child(badge(theme, Tone::Accent, format!("{active_total} linked")))
        .child(badge(
            theme,
            Tone::Warning,
            format!("{unused_total} unlinked"),
        ));
    if app.profiles.pending {
        summary = summary.child(hint(theme, "Updating sizes…"));
    }
    page = page.child(summary).child(group(
        theme,
        format!("Linked to games · {active_total}"),
        active_rows,
    ));
    if unused_total > 0 {
        page = page.child(info_callout(
            theme,
            Tone::Warning,
            "An unlinked profile can still be used by a running game. Close the game before deleting it. Deletion permanently removes its saves.",
        ));
    }
    page.child(group(
        theme,
        format!("Not linked to a game · {unused_total}"),
        unused_rows,
    ))
    .into_any_element()
}

fn profiles_header(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let reload = reload_profiles_button(app, view, "profiles-reload", "Reload");
    let mut action = gpui::div().h_flex().items_center().gap(px(8.0));
    if app.profiles.pending && app.profiles.loaded {
        action = action.child(Spinner::new().small().color(theme.color.accent.hsla()));
    }
    SectionHeader::new("Profiles")
        .description(
            "Per-game data folders. A folder can remain after its library entry is removed.",
        )
        .action(action.child(reload))
        .into_any_element()
}

fn reload_profiles_button(
    app: &Desktop,
    view: &Entity<Desktop>,
    id: &'static str,
    label: &'static str,
) -> AppButton {
    let entity = view.clone();
    AppButton::new(id)
        .label(label)
        .icon(IconName::RefreshCw)
        .small()
        .outline()
        .disabled(app.profiles.pending)
        .tooltip(if app.profiles.pending {
            "Reading profiles…"
        } else {
            "Reload profile list"
        })
        .on_click(move |_, window, cx| {
            entity.update(cx, |this, cx| this.load_profiles(window, cx));
        })
}

fn profiles_loading(theme: &UiTheme) -> AnyElement {
    gpui::div()
        .w_full()
        .rounded(px(theme.radius.card))
        .border_1()
        .border_dashed()
        .border_color(theme.color.border.hsla())
        .child(
            gpui::div()
                .v_flex()
                .w_full()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .py(px(48.0))
                .child(Spinner::new().small().color(theme.color.accent.hsla()))
                .child(
                    gpui::div()
                        .text_size(px(theme.text.subtitle))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.color.text.hsla())
                        .child("Reading profiles…"),
                )
                .child(hint(
                    theme,
                    "Apparent sizes can take a moment for large profiles.",
                )),
        )
        .into_any_element()
}

fn profiles_error(
    theme: &UiTheme,
    app: &Desktop,
    view: &Entity<Desktop>,
    message: String,
) -> AnyElement {
    let retry = reload_profiles_button(app, view, "profiles-retry", "Retry");
    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(8.0))
        .child(info_callout(theme, Tone::Danger, message))
        .child(gpui::div().h_flex().justify_end().child(retry))
        .into_any_element()
}

fn profile_row(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    profile: &ProfileSummary,
) -> AnyElement {
    let active = profile.game_title.is_some();
    let title = profile
        .game_title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .map_or_else(|| format!("Profile {}", profile.id), str::to_owned);
    let mut meta = gpui::div()
        .h_flex()
        .items_center()
        .gap(px(6.0))
        .child(badge(
            theme,
            if active { Tone::Accent } else { Tone::Warning },
            if active { "Linked" } else { "Unlinked" },
        ))
        .child(hint(theme, format!("Profile {}", profile.id)));
    if !profile.exists {
        meta = meta.child(badge(theme, Tone::Neutral, "Folder unavailable"));
    }

    let directory = profile.directory.clone();
    let reveal = AppButton::new(("profile-reveal", profile.id))
        .icon(IconName::FolderOpen)
        .small()
        .tooltip(if profile.exists {
            "Show profile folder"
        } else {
            "Profile folder is not available"
        })
        .aria_label(format!("Show profile folder for {}", profile.id))
        .disabled(!profile.exists)
        .on_click(move |_, _, cx| cx.reveal_path(&directory));
    let delete_entity = view.clone();
    let id = profile.id;
    let delete = (!active).then(|| {
        AppButton::new(("profile-delete", id))
            .label("Delete")
            .icon(IconName::Trash)
            .small()
            .danger()
            .tooltip("Delete this unlinked profile and its saves")
            .aria_label(format!("Delete profile {id}"))
            .disabled(app.busy() || app.profiles.pending || !profile.exists)
            .on_click(move |_, window, cx| {
                delete_entity.update(cx, |this, cx| {
                    this.delete_unused_profile(id, window, cx);
                });
            })
    });
    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(12.0))
        .px(px(theme.space.md))
        .py(theme.row_padding_y)
        .child(icon_tile(
            theme,
            if active {
                IconName::Gamepad2
            } else {
                IconName::Archive
            },
            if active { Tone::Accent } else { Tone::Warning },
            38.0,
        ))
        .child(
            gpui::div()
                .v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.0))
                .child(
                    gpui::div()
                        .h_flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            gpui::div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(theme.text.body))
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(theme.color.text.hsla())
                                .child(title),
                        )
                        .child(gpui::div().flex_shrink_0().child(meta)),
                )
                .child(
                    gpui::div()
                        .w_full()
                        .truncate()
                        .text_size(px(theme.text.caption))
                        .text_color(theme.color.text_tertiary.hsla())
                        .child(profile.directory.display().to_string()),
                ),
        )
        .child(
            gpui::div()
                .v_flex()
                .items_end()
                .gap(px(1.0))
                .flex_shrink_0()
                .child(
                    gpui::div()
                        .text_size(px(theme.text.label))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.color.text_secondary.hsla())
                        .child(format_profile_size(profile.bytes)),
                )
                .child(hint(theme, "Apparent size")),
        )
        .child(
            gpui::div()
                .h_flex()
                .items_center()
                .gap(px(4.0))
                .flex_shrink_0()
                .child(reveal)
                .when_some(delete, |this, delete| this.child(delete)),
        )
        .into_any_element()
}

fn profile_empty_row(theme: &UiTheme, message: &'static str) -> AnyElement {
    gpui::div()
        .px(px(theme.space.md))
        .py(theme.row_padding_y)
        .text_size(px(theme.text.label))
        .text_color(theme.color.text_tertiary.hsla())
        .child(message)
        .into_any_element()
}

/// Formats an apparent profile size for a compact row.
pub(super) fn format_profile_size(bytes: Option<u64>) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let Some(bytes) = bytes else {
        return "Size unavailable".into();
    };
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

fn maintenance_tab(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let busy = app.busy();
    let storage = group(
        theme,
        "Storage",
        [
            path_setting(
                app,
                theme,
                DATA_ROOT,
                "Data directory",
                &app.data_root,
                gamemanager_ui_components::RevealKind::Directory,
            ),
            path_setting(
                app,
                theme,
                LIBRARY_FILE,
                "Library snapshot",
                &app.data_root.join("library.toml"),
                gamemanager_ui_components::RevealKind::File,
            ),
            path_setting(
                app,
                theme,
                PROFILES,
                "Game profiles",
                &app.data_root.join("profiles"),
                gamemanager_ui_components::RevealKind::Directory,
            ),
            path_setting(
                app,
                theme,
                RUNTIMES,
                "Shared runtimes",
                &app.data_root.join("runtimes"),
                gamemanager_ui_components::RevealKind::Directory,
            ),
        ],
    );

    let mut levels = gpui::div().h_flex().gap(px(3.0));
    for (index, level) in Level::ALL.into_iter().enumerate() {
        let entity = view.clone();
        let selected = app.preferences.log_level == level;
        levels = levels.child(
            AppButton::new(("log-level", index))
                .label(level.label())
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| this.set_log_level(level, window, cx));
                }),
        );
    }
    let clear_entity = view.clone();
    let diagnostics = group(
        theme,
        "Diagnostics",
        [
            row(
                theme,
                "Log level",
                Some("Launch and runtime detail"),
                levels,
            ),
            path_setting(
                app,
                theme,
                LOG_FILE,
                "Log file",
                &app.log_path,
                gamemanager_ui_components::RevealKind::File,
            ),
            row(
                theme,
                "Clear log file",
                Some("Keeps the current file"),
                AppButton::new("clear-log")
                    .label("Clear log")
                    .icon(IconName::Trash)
                    .small()
                    .outline()
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        clear_entity.update(cx, |this, cx| this.clear_log(window, cx));
                    }),
            ),
        ],
    );

    let reset_entity = view.clone();
    let reset = group(
        theme,
        "Reset",
        [row(
            theme,
            "Restore default settings",
            Some("Games, profiles, and runtimes are kept"),
            AppButton::new("reset-preferences")
                .label("Restore defaults")
                .icon(IconName::RefreshCw)
                .small()
                .outline()
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    reset_entity.update(cx, |this, cx| this.reset_preferences(window, cx));
                }),
        )],
    );

    let version = env!("CARGO_PKG_VERSION");
    let about = group(
        theme,
        "About",
        [row(
            theme,
            "GameManager",
            Some("Native, NW.js, UMU, and External runners"),
            gpui::div()
                .h_flex()
                .items_center()
                .gap(px(6.0))
                .child(badge(theme, Tone::Neutral, format!("v{version}")))
                .child(
                    Icon::new(IconName::Gamepad2)
                        .size(px(16.0))
                        .text_color(theme.color.text_tertiary.hsla()),
                ),
        )],
    );

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(storage)
        .child(diagnostics)
        .child(reset)
        .child(about)
        .into_any_element()
}

fn path_setting(
    app: &Desktop,
    theme: &UiTheme,
    key: &str,
    label: &str,
    path: &std::path::Path,
    kind: gamemanager_ui_components::RevealKind,
) -> AnyElement {
    let Some(state) = app.paths.get(key) else {
        return gpui::div().into_any_element();
    };
    gpui::div()
        .px(px(16.0))
        .py(px(10.0))
        .child(path_field(theme, &state, label, path, kind))
        .into_any_element()
}
