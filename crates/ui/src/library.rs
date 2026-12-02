//! Library: a calm, searchable grid or list of the user's games.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::button::{Button, ButtonVariants as _};
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Sizable as _, StyledExt as _,
};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, ClickEvent, Entity, FontWeight, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window, px,
};

use gamemanager_api::{GameSummary, LibrarySort, LibraryView, RunnerKind};
use gamemanager_ui_components::form_controls::TextInput;
use gamemanager_ui_components::navigation::{
    ContextMenuExt as _, DropdownMenu as _, PopupMenuItem,
};
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{AppButton, PageHeader, Tone, ToolbarGroup, badge, empty_state};

use super::controls::{
    blocked_reason, error_banner, game_ready, page_scroll, runner_badge, runner_tone, sort_label,
};
use super::launch::launch_surface;
use super::shell::Desktop;

/// Responsive cover count. `available_width` excludes page padding.
pub(super) fn columns(available_width: f32, compact: bool) -> usize {
    let target = if compact { 128.0 } else { 168.0 };
    (available_width.max(320.0) / target)
        .round()
        .clamp(2.0, 7.0) as usize
}

pub(super) fn library_page(
    app: &Desktop,
    view: &Entity<Desktop>,
    window: &mut Window,
    theme: &UiTheme,
) -> AnyElement {
    let busy = app.busy();
    let visible = app.visible();
    let shown = visible.len();
    let total = app.games.len();
    let count_text = if shown == total {
        format!("{total} {} in your library.", games_word(total))
    } else {
        format!("{shown} of {total} games shown.")
    };

    let header = PageHeader::new("Library")
        .icon(IconName::Gamepad2, Tone::Accent)
        .description(count_text);

    let toolbar = toolbar(app, view, theme);
    let mut content = gpui::div()
        .v_flex()
        .w_full()
        .gap(gpui::px(18.0))
        .child(header)
        .child(toolbar);
    if let Some(launch) = launch_surface(app, view, theme) {
        content = content.child(launch);
    }
    if let Some(error) = app.error.clone() {
        content = content.child(error_banner(error, view, theme));
    }

    if !app.loaded() {
        content = content.child(empty_state(
            theme,
            IconName::Gamepad2,
            if busy {
                "Loading library…"
            } else {
                "Unable to read library"
            },
            app.error
                .as_deref()
                .unwrap_or("Your games will appear here."),
            None,
        ));
    } else if visible.is_empty() {
        let action = if app.games.is_empty() {
            let add = view.clone();
            let scan = view.clone();
            gpui::div()
                .h_flex()
                .gap(gpui::px(8.0))
                .child(
                    AppButton::new("empty-add")
                        .label("Add game")
                        .icon(IconName::Plus)
                        .primary()
                        .on_click(move |_, window, cx| {
                            add.update(cx, |this, cx| this.open_editor(None, window, cx));
                        }),
                )
                .child(
                    AppButton::new("empty-scan")
                        .label("Scan folder")
                        .icon(IconName::FolderSearch)
                        .outline()
                        .on_click(move |_, window, cx| {
                            scan.update(cx, |this, cx| this.open_scan(window, cx));
                        }),
                )
                .into_any_element()
        } else {
            gpui::div().into_any_element()
        };
        content = content.child(empty_state(
            theme,
            IconName::Gamepad2,
            if app.games.is_empty() {
                "No games yet"
            } else {
                "No matches"
            },
            if app.games.is_empty() {
                "Add a game, scan a folder, or drop a game file or game folder here."
            } else {
                "Try another search or runner filter."
            },
            Some(action),
        ));
    } else {
        content = content.child(match app.preferences.view {
            LibraryView::Cards => cards(app, view, &visible, window, theme),
            LibraryView::List => list(app, view, &visible, theme),
        });
    }

    page_scroll("library-page", content)
}

fn toolbar(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let busy = app.busy();
    let search = gpui::div().flex_1().max_w(gpui::px(440.0)).child(
        TextInput::new(&app.search)
            .cleanable(true)
            .aria_label("Search games")
            .prefix(
                Icon::new(IconName::Search)
                    .size(gpui::px(15.0))
                    .text_color(theme.color.text_tertiary.hsla()),
            ),
    );

    let filter_entity = view.clone();
    let filter_label = app.runner_filter.map_or("All runners", |kind| kind.label());
    let current_filter = app.runner_filter;
    let filter = {
        let filter_entity = filter_entity.clone();
        Button::new("runner-filter")
            .icon(Icon::new(IconName::ListFilter).size(gpui::px(16.0)))
            .ghost()
            .small()
            .tooltip(format!("Runner: {filter_label}"))
            .accessibility_label(format!("Filter by runner: {filter_label}"))
            .disabled(busy)
            .dropdown_menu(move |menu, _, _| {
                let mut menu = menu.item(
                    PopupMenuItem::new("All runners")
                        .checked(current_filter.is_none())
                        .on_click({
                            let entity = filter_entity.clone();
                            move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    this.runner_filter = None;
                                    cx.notify();
                                });
                            }
                        }),
                );
                for kind in RunnerKind::ALL {
                    let entity = filter_entity.clone();
                    menu = menu.item(
                        PopupMenuItem::new(kind.label())
                            .checked(current_filter == Some(kind))
                            .on_click(move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    this.runner_filter = Some(kind);
                                    cx.notify();
                                });
                            }),
                    );
                }
                menu
            })
    };

    let mut views = ToolbarGroup::new();
    for (index, (choice, icon, label)) in [
        (LibraryView::Cards, IconName::LayoutGrid, "Cards"),
        (LibraryView::List, IconName::List, "List"),
    ]
    .into_iter()
    .enumerate()
    {
        let entity = view.clone();
        views = views.child(
            AppButton::new(("view", index))
                .icon(icon)
                .small()
                .tooltip(label)
                .aria_label(format!("Show {label}"))
                .selected(app.preferences.view == choice)
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| this.set_view(choice, window, cx));
                }),
        );
    }
    if app.preferences.view == LibraryView::Cards {
        let entity = view.clone();
        let compact = app.preferences.compact_grid;
        views = views.child(
            AppButton::new("density")
                .icon(if compact {
                    IconName::Columns3
                } else {
                    IconName::Rows3
                })
                .small()
                .tooltip(if compact {
                    "Use comfortable covers"
                } else {
                    "Use compact covers"
                })
                .aria_label("Toggle cover density")
                .selected(compact)
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.set_compact_grid(!compact, window, cx);
                    });
                }),
        );
    }

    let refresh_entity = view.clone();
    let refresh = AppButton::new("library-refresh")
        .icon(IconName::RefreshCw)
        .small()
        .tooltip("Refresh")
        .aria_label("Refresh library")
        .disabled(busy)
        .on_click(move |_, window, cx| {
            refresh_entity.update(cx, |this, cx| this.refresh(window, cx));
        });

    let sort_entity = view.clone();
    let current_sort = app.preferences.sort;
    let sort = Button::new("sort")
        .icon(Icon::new(IconName::ArrowUpDown).size(gpui::px(16.0)))
        .ghost()
        .small()
        .tooltip(format!("Sort: {}", sort_label(app.preferences.sort)))
        .accessibility_label(format!(
            "Sort games by {}",
            sort_label(app.preferences.sort)
        ))
        .disabled(busy)
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for (label, order) in [
                ("Title", LibrarySort::Title),
                ("Recently added", LibrarySort::Added),
                ("Runner", LibrarySort::Runner),
            ] {
                let entity = sort_entity.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .checked(current_sort == order)
                        .on_click(move |_, window, cx| {
                            entity.update(cx, |this, cx| this.set_sort(order, window, cx));
                        }),
                );
            }
            menu
        });

    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(gpui::px(8.0))
        .child(search)
        .child(filter)
        .child(refresh)
        .child(gpui::div().flex_1())
        .child(views)
        .child(sort)
        .into_any_element()
}

fn cards(
    app: &Desktop,
    view: &Entity<Desktop>,
    visible: &[&GameSummary],
    window: &Window,
    theme: &UiTheme,
) -> AnyElement {
    let width = (window.viewport_size().width.as_f32() - 56.0).min(1160.0);
    let columns = columns(width, app.preferences.compact_grid);
    let gap = 14.0;
    let tile_width =
        ((width - (columns.saturating_sub(1)) as f32 * gap) / columns as f32).max(110.0);
    let height = tile_width * 4.0 / 3.0;
    let mut content = gpui::div().v_flex().w_full().gap(gpui::px(gap));
    for chunk in visible.chunks(columns) {
        let mut row = gpui::div()
            .h_flex()
            .w_full()
            .items_start()
            .gap(gpui::px(gap));
        for game in chunk {
            row = row.child(card(app, view, game, height, theme));
        }
        for _ in chunk.len()..columns {
            row = row.child(gpui::div().flex_1());
        }
        content = content.child(row);
    }
    content.into_any_element()
}

fn card(
    app: &Desktop,
    view: &Entity<Desktop>,
    game: &GameSummary,
    height: f32,
    theme: &UiTheme,
) -> AnyElement {
    let id = game.id;
    let title = game.title.clone();
    let runner = game.runner;
    let selected = app.selected == Some(id);
    let busy = app.busy();
    let ready = game_ready(app, game);
    let reason = blocked_reason(app, game);
    let initial = game
        .title
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let fallback = {
        let initial = initial.clone();
        let foreground = theme.color.text_tertiary.hsla();
        move || {
            gpui::div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(gpui::px(40.0))
                .font_weight(FontWeight::LIGHT)
                .text_color(foreground)
                .child(initial.clone())
                .into_any_element()
        }
    };
    let image = match app.covers.get(&id) {
        Some(path) => gpui::img(path.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_fallback(fallback)
            .into_any_element(),
        None => fallback(),
    };
    let frame = gpui::div()
        .relative()
        .w_full()
        .h(gpui::px(height))
        .rounded(px(theme.radius.control))
        .overflow_hidden()
        .bg(theme.color.surface_alt.hsla())
        .child(image)
        .child(
            gpui::div()
                .absolute()
                .top(px(8.0))
                .left(px(8.0))
                .child(runner_badge(theme, runner)),
        )
        .when(!ready, |this| {
            this.child(
                gpui::div()
                    .absolute()
                    .top(px(8.0))
                    .right(px(8.0))
                    .child(badge(theme, Tone::Warning, "Setup")),
            )
        });

    let selected_background = theme.color.accent_soft.hsla();
    let meta_color = if selected {
        theme.color.text_secondary.hsla()
    } else {
        theme.color.text_tertiary.hsla()
    };
    let play = view.clone();
    let edit = view.clone();
    let menu_entity = view.clone();
    let select = view.clone();
    gpui::div()
        .id(("game", id))
        .flex_1()
        .min_w_0()
        .v_flex()
        .gap(px(7.0))
        .p(px(7.0))
        .rounded(px(theme.radius.card))
        .border_1()
        .border_color(if selected {
            theme.color.accent.hsla()
        } else {
            theme.color.border_subtle.hsla()
        })
        .bg(if selected {
            selected_background
        } else {
            theme.color.surface.hsla()
        })
        .hover(move |style| {
            if selected {
                style.bg(selected_background)
            } else {
                style
                    .bg(theme.color.surface_hover.hsla())
                    .border_color(theme.color.border_strong.hsla())
            }
        })
        .on_click(move |event: &ClickEvent, window, cx| {
            select.update(cx, |this, cx| {
                this.select_game(id, cx);
                this.focus.focus(window, cx);
                if event.click_count() == 2 {
                    this.launch(id, window, cx);
                }
            });
        })
        .context_menu(move |menu, _, _| {
            let launch = menu_entity.clone();
            let settings = menu_entity.clone();
            let logs = menu_entity.clone();
            let remove = menu_entity.clone();
            menu.item(
                PopupMenuItem::new("Launch")
                    .disabled(busy || !ready)
                    .on_click(move |_, window, cx| {
                        launch.update(cx, |this, cx| this.launch(id, window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new("Game settings…")
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        settings.update(cx, |this, cx| this.open_editor(Some(id), window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new("Show launch log").on_click(move |_, window, cx| {
                    logs.update(cx, |this, cx| this.reveal_launch_log(id, window, cx));
                }),
            )
            .separator()
            .item(
                PopupMenuItem::new("Remove…")
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        remove.update(cx, |this, cx| this.remove(id, window, cx));
                    }),
            )
        })
        .child(frame)
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(2.0))
                .child(
                    gpui::div()
                        .v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.0))
                        .child(
                            gpui::div()
                                .w_full()
                                .truncate()
                                .text_size(px(theme.text.body))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.color.text.hsla())
                                .child(title.clone()),
                        )
                        .when_some(game.wine_prefix.clone(), |this, prefix| {
                            this.child(
                                gpui::div()
                                    .w_full()
                                    .truncate()
                                    .text_size(px(theme.text.caption))
                                    .text_color(meta_color)
                                    .child(format!("Wine prefix: {prefix}")),
                            )
                        }),
                )
                .child(
                    AppButton::new(("play-game", id))
                        .icon(IconName::Play)
                        .small()
                        .tooltip(reason.clone().unwrap_or_else(|| "Launch".into()))
                        .aria_label(format!("Launch {title}"))
                        .disabled(busy || !ready)
                        .on_click(move |_, window, cx| {
                            play.update(cx, |this, cx| this.launch(id, window, cx));
                        }),
                )
                .child(
                    AppButton::new(("edit-game", id))
                        .icon(IconName::Settings2)
                        .small()
                        .tooltip("Game settings")
                        .aria_label(format!("Settings for {title}"))
                        .disabled(busy)
                        .on_click(move |_, window, cx| {
                            edit.update(cx, |this, cx| this.open_editor(Some(id), window, cx));
                        }),
                ),
        )
        .into_any_element()
}

fn list(
    app: &Desktop,
    view: &Entity<Desktop>,
    visible: &[&GameSummary],
    theme: &UiTheme,
) -> AnyElement {
    let mut rows = gpui::div().v_flex().w_full().gap(px(5.0));
    for game in visible {
        rows = rows.child(list_row(app, view, game, theme));
    }
    rows.into_any_element()
}

fn list_row(
    app: &Desktop,
    view: &Entity<Desktop>,
    game: &GameSummary,
    theme: &UiTheme,
) -> AnyElement {
    let id = game.id;
    let title = game.title.clone();
    let runner = game.runner;
    let selected = app.selected == Some(id);
    let busy = app.busy();
    let ready = game_ready(app, game);
    let reason = blocked_reason(app, game);
    let initial = game
        .title
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    let fallback = {
        let initial = initial.clone();
        let foreground = theme.color.text_tertiary.hsla();
        move || {
            gpui::div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(17.0))
                .text_color(foreground)
                .child(initial.clone())
                .into_any_element()
        }
    };
    let image = match app.covers.get(&id) {
        Some(path) => gpui::img(path.clone())
            .size_full()
            .object_fit(ObjectFit::Cover)
            .with_fallback(fallback)
            .into_any_element(),
        None => fallback(),
    };
    let selected_background = theme.color.accent_soft.hsla();
    let meta_color = if selected {
        theme.color.text_secondary.hsla()
    } else {
        theme.color.text_tertiary.hsla()
    };
    let play = view.clone();
    let edit = view.clone();
    let menu_entity = view.clone();
    let select = view.clone();
    gpui::div()
        .id(("row", id))
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(12.0))
        .p(px(8.0))
        .rounded(px(theme.radius.control))
        .border_1()
        .border_color(if selected {
            theme.color.accent.hsla()
        } else {
            theme.color.border_subtle.hsla()
        })
        .bg(if selected {
            selected_background
        } else {
            theme.color.surface.hsla()
        })
        .hover(move |style| {
            if selected {
                style.bg(selected_background)
            } else {
                style.bg(theme.color.surface_hover.hsla())
            }
        })
        .on_click(move |event: &ClickEvent, window, cx| {
            select.update(cx, |this, cx| {
                this.select_game(id, cx);
                this.focus.focus(window, cx);
                if event.click_count() == 2 {
                    this.launch(id, window, cx);
                }
            });
        })
        .context_menu(move |menu, _, _| {
            let launch = menu_entity.clone();
            let settings = menu_entity.clone();
            let logs = menu_entity.clone();
            let remove = menu_entity.clone();
            menu.item(
                PopupMenuItem::new("Launch")
                    .disabled(busy || !ready)
                    .on_click(move |_, window, cx| {
                        launch.update(cx, |this, cx| this.launch(id, window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new("Game settings…")
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        settings.update(cx, |this, cx| this.open_editor(Some(id), window, cx));
                    }),
            )
            .item(
                PopupMenuItem::new("Show launch log").on_click(move |_, window, cx| {
                    logs.update(cx, |this, cx| this.reveal_launch_log(id, window, cx));
                }),
            )
            .separator()
            .item(
                PopupMenuItem::new("Remove…")
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        remove.update(cx, |this, cx| this.remove(id, window, cx));
                    }),
            )
        })
        .child(
            gpui::div()
                .w(px(38.0))
                .h(px(48.0))
                .flex_shrink_0()
                .rounded(px(theme.radius.small))
                .overflow_hidden()
                .bg(theme.color.surface_alt.hsla())
                .child(image),
        )
        .child(
            gpui::div()
                .v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.0))
                .child(
                    gpui::div()
                        .w_full()
                        .truncate()
                        .text_size(px(theme.text.body))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.color.text.hsla())
                        .child(title.clone()),
                )
                .child(
                    gpui::div()
                        .h_flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(badge(theme, runner_tone(runner), runner.label()))
                        .when_some(game.wine_prefix.clone(), |this, prefix| {
                            this.child(
                                gpui::div()
                                    .text_size(px(theme.text.caption))
                                    .text_color(meta_color)
                                    .child(format!("Wine · {prefix}")),
                            )
                        })
                        .when(!ready, |this| {
                            this.child(badge(theme, Tone::Warning, "Setup"))
                        }),
                ),
        )
        .child(
            AppButton::new(("row-play", id))
                .icon(IconName::Play)
                .small()
                .tooltip(reason.unwrap_or_else(|| "Launch".into()))
                .aria_label(format!("Launch {title}"))
                .disabled(busy || !ready)
                .on_click(move |_, window, cx| {
                    play.update(cx, |this, cx| this.launch(id, window, cx));
                }),
        )
        .child(
            AppButton::new(("row-edit", id))
                .icon(IconName::Settings2)
                .small()
                .tooltip("Game settings")
                .aria_label(format!("Settings for {title}"))
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    edit.update(cx, |this, cx| this.open_editor(Some(id), window, cx));
                }),
        )
        .into_any_element()
}

fn games_word(count: usize) -> &'static str {
    if count == 1 { "game" } else { "games" }
}
