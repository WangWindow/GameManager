//! Settings dialog: general preferences, components, Python, and maintenance.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{Icon, StyledExt as _};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, IntoElement, ParentElement as _, Styled as _, Window, px,
};

use gamemanager_api::{
    DesignSystem, Level, LibrarySort, LibraryView, RunnerKind, ScanOptions, ThemePreference,
};
use gamemanager_ui_components::composition::scroll_area;
use gamemanager_ui_components::form_controls::NativeSelect;
use gamemanager_ui_components::selection::Switch;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, Tone, badge, hint, setting_row as row, settings_group as group,
};

use super::components::components_content;
use super::controls::path_field;
use super::paths::{DATA_ROOT, LIBRARY_FILE, LOG_FILE, PROFILES, RUNTIMES};
use super::python::python_content;
use super::scan::{depth_stepper, step_depth};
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
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| {
                        this.settings_tab = tab;
                        cx.notify();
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
        .accessibility_label("Record runner output")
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
            "Record console output",
            Some("Append to launch.log"),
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

    let mut orphan_rows = Vec::new();
    if app.orphan_profiles.is_empty() {
        orphan_rows.push(row(
            theme,
            "No unused profiles",
            Some("Profiles in use are kept with their games"),
            gpui::div(),
        ));
    } else {
        for profile in &app.orphan_profiles {
            let delete_entity = view.clone();
            let directory = profile.directory.clone();
            let id = profile.id;
            orphan_rows.push(row(
                theme,
                format!("Profile {id}"),
                Some(profile.directory.display().to_string()),
                gpui::div()
                    .h_flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        AppButton::new(("orphan-reveal", id))
                            .icon(IconName::FolderOpen)
                            .small()
                            .outline()
                            .tooltip("Show profile folder")
                            .on_click(move |_, _, cx| cx.reveal_path(&directory)),
                    )
                    .child(
                        AppButton::new(("orphan-delete", id))
                            .label("Delete")
                            .icon(IconName::Trash)
                            .small()
                            .danger()
                            .tooltip("Delete this profile and its saves")
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                delete_entity.update(cx, |this, cx| {
                                    this.delete_orphan_profile(id, window, cx);
                                });
                            }),
                    ),
            ));
        }
    }
    let profiles = group(theme, "Unused profiles", orphan_rows);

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
        [
            row(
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
            ),
            row(
                theme,
                "Shortcuts",
                Some("Search, refresh, and game settings"),
                gpui::div()
                    .h_flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(hint(theme, "Ctrl+F"))
                    .child(hint(theme, "Ctrl+R"))
                    .child(hint(theme, "Ctrl+,"))
                    .child(hint(theme, "Shift+F10")),
            ),
        ],
    );

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(storage)
        .child(profiles)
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
