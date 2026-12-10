//! Library cards, search results, and the add tile.

use cpui::{Align, Bitmap, Color, CursorIcon, IconName, Style, Ui};

use gamemanager_api::{GameSummary, LibrarySort, LibraryView};

use crate::app::GameManager;
use crate::design::{CONTROL_GAP, PAGE_PADDING, ROW_GAP, SECTION_GAP, compact_icon_button};
use crate::locale;

const GAP: f32 = SECTION_GAP;
const CARD_WIDTH: f32 = 144.0;
const CARD_PADDING: f32 = 8.0;
const LIST_ROW_HEIGHT: f32 = 68.0;
const LIST_COVER_WIDTH: f32 = 36.0;
const LIST_COVER_HEIGHT: f32 = 48.0;

#[derive(Clone, Copy)]
struct CardMetrics {
    width: f32,
    height: f32,
    cover_width: f32,
    cover_height: f32,
}

#[derive(Clone, Copy)]
struct CardView {
    theme: cpui::Theme,
    metrics: CardMetrics,
    hovered: bool,
    busy: bool,
}

fn card_metrics() -> CardMetrics {
    // Keep the outer card steady as the window changes; only the column count
    // responds. Artwork stays 3:4, with just enough padding for a quiet frame.
    let width = CARD_WIDTH;
    let cover_width = width - 2.0 * CARD_PADDING - 2.0;
    let cover_height = (cover_width * 4.0 / 3.0).round();
    let title_and_padding = 2.0 * CARD_PADDING + 20.0 + 8.0 + 2.0;
    CardMetrics {
        width,
        height: cover_height + title_and_padding,
        cover_width,
        cover_height,
    }
}

fn card_columns(window_width: f32) -> usize {
    ((window_width - 2.0 * PAGE_PADDING + GAP) / (CARD_WIDTH + GAP))
        .floor()
        .max(1.0) as usize
}

/// Shows the library in a fixed-size card grid or a compact virtualized list.
pub(crate) fn library(app: &mut GameManager, ui: &mut Ui<'_>) {
    let theme = ui.theme();
    let busy = app.busy.is_some();
    let Some(snapshot) = app.snapshot.as_ref() else {
        ui.column().w_fill().h_fill().p(16).children(|ui| {
            ui.empty(cpui::t!("library-loading"))
                .icon(IconName::Refresh)
                .description(cpui::t!("library-loading-description"));
        });
        return;
    };
    let indices = visible_indices(snapshot, &app.search, app.sort);
    let metrics = card_metrics();
    let covers = &app.covers;
    let hovered_game = app.hovered_game;
    let mut next_hovered = None;
    let mut add = false;
    let mut retry = false;
    let mut play = None;
    let mut edit = None;
    let mut setup = false;

    ui.column()
        .w_fill()
        .h_fill()
        .p(PAGE_PADDING)
        .gap(SECTION_GAP)
        .children(|ui| {
            if let Some(error) = app.error.clone() {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.alert(error)
                        .danger()
                        .title(cpui::t!("library-refresh-failed"));
                    if ui
                        .button(cpui::t!("action-retry"))
                        .outline()
                        .small()
                        .clicked()
                    {
                        retry = true;
                    }
                });
            }

            match app.library_view {
                LibraryView::Cards => {
                    let columns = card_columns(ui.window_size().0);
                    let rows = (indices.len() + 1).div_ceil(columns);
                    ui.key("library-cards", |ui| {
                        ui.list(rows)
                            .row_height(metrics.height)
                            .fill()
                            .show(|ui, row| {
                                ui.row().w_fill().gap(GAP).items_start().children(|ui| {
                                    for column in 0..columns {
                                        let position = row * columns + column;
                                        if position == 0 {
                                            let style = Style::column()
                                                .w(metrics.width)
                                                .h(metrics.height)
                                                .bg(theme.surface)
                                                .border(1, theme.border)
                                                .rounded(theme.radius_lg)
                                                .shadow(12, 2, theme.shadow)
                                                .justify_center()
                                                .items_center();
                                            let (_, response) = ui
                                                .container(style)
                                                .hover(|style| style.border(1, theme.border_strong))
                                                .disabled(busy)
                                                .children_with_response(|ui| {
                                                    ui.icon(IconName::Plus)
                                                        .size(36.0)
                                                        .text_color(theme.muted_foreground);
                                                });
                                            if response.hovered() {
                                                ui.set_cursor(CursorIcon::Pointer);
                                            }
                                            if response.clicked() {
                                                add = true;
                                            }
                                        } else if let Some(&game_index) = indices.get(position - 1)
                                        {
                                            let game = &snapshot.games[game_index];
                                            ui.key(game.id, |ui| {
                                                let hovered = card(
                                                    ui,
                                                    game,
                                                    CardView {
                                                        theme,
                                                        metrics,
                                                        hovered: hovered_game == Some(game.id),
                                                        busy,
                                                    },
                                                    covers
                                                        .get(&game.id)
                                                        .filter(|(path, _)| {
                                                            game.cover_image.as_deref()
                                                                == Some(path.as_path())
                                                        })
                                                        .map(|(_, bitmap)| bitmap),
                                                    |action| match action {
                                                        Action::Play => play = Some(game.id),
                                                        Action::Edit => edit = Some(game.id),
                                                        Action::Setup => setup = true,
                                                    },
                                                );
                                                if hovered {
                                                    next_hovered = Some(game.id);
                                                }
                                            });
                                        }
                                    }
                                });
                            });
                    });
                }
                LibraryView::List if indices.is_empty() => {
                    ui.text(cpui::t!("library-empty")).text_sm().muted();
                }
                LibraryView::List => {
                    ui.key("library-list", |ui| {
                        ui.list(indices.len())
                            .row_height(LIST_ROW_HEIGHT)
                            .fill()
                            .show(|ui, row| {
                                let game = &snapshot.games[indices[row]];
                                let cover = covers
                                    .get(&game.id)
                                    .filter(|(path, _)| {
                                        game.cover_image.as_deref() == Some(path.as_path())
                                    })
                                    .map(|(_, bitmap)| bitmap);
                                ui.key(game.id, |ui| {
                                    game_row(ui, game, cover, theme, busy, |action| match action {
                                        Action::Play => play = Some(game.id),
                                        Action::Edit => edit = Some(game.id),
                                        Action::Setup => setup = true,
                                    });
                                });
                            });
                    });
                }
            }
        });

    app.hovered_game = next_hovered;

    if let Some(id) = play {
        app.start_launch(id);
    }
    if let Some(id) = edit {
        app.open_editor(ui, Some(id));
    }
    if setup {
        app.view = crate::app::View::Manage;
        app.manage = crate::app::ManageTab::Components;
    }
    if add {
        app.open_editor(ui, None);
    }
    if retry {
        app.load_snapshot();
    }
}

fn game_row(
    ui: &mut Ui<'_>,
    game: &GameSummary,
    cover: Option<&Bitmap>,
    theme: cpui::Theme,
    busy: bool,
    mut on: impl FnMut(Action),
) {
    let row = ui
        .container(
            Style::row()
                .w_fill()
                .h(LIST_ROW_HEIGHT)
                .px(10)
                .gap(ROW_GAP)
                .items_center()
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius),
        )
        .hover(|style| style.border(1, theme.border_strong));
    row.children(|ui| {
        ui.stack()
            .w(LIST_COVER_WIDTH)
            .h(LIST_COVER_HEIGHT)
            .children(|ui| {
                if let Some(bitmap) = cover {
                    ui.image(bitmap).size(LIST_COVER_WIDTH, LIST_COVER_HEIGHT);
                } else {
                    ui.container(
                        Style::default()
                            .w_fill()
                            .h_fill()
                            .bg(theme.muted)
                            .rounded(theme.radius_sm)
                            .justify_center()
                            .items_center(),
                    )
                    .children(|ui| {
                        ui.text(initials(&game.title)).text_size(16.0).muted();
                    });
                }
            });

        ui.column().w_fill().gap(4).children(|ui| {
            ui.text(&game.title).font_semibold().truncate().w_fill();
            ui.row().items_center().gap(CONTROL_GAP).children(|ui| {
                ui.badge(locale::runner(game.runner));
                if game.needs_setup {
                    ui.badge(cpui::t!("badge-setup-needed"))
                        .warning()
                        .icon(IconName::Warning);
                }
            });
        });

        ui.row().items_center().gap(CONTROL_GAP).children(|ui| {
            let primary_name = if game.needs_setup {
                cpui::t!("action-set-up-game", title = game.title.as_str())
            } else {
                cpui::t!("action-play-game", title = game.title.as_str())
            };
            let primary_icon = if game.needs_setup {
                IconName::Gear
            } else {
                IconName::Play
            };
            if compact_icon_button(ui, primary_icon, primary_name)
                .primary()
                .disabled(busy)
                .clicked()
            {
                on(if game.needs_setup {
                    Action::Setup
                } else {
                    Action::Play
                });
            }
            let edit_name = cpui::t!("action-edit-game", title = game.title.as_str());
            if compact_icon_button(ui, IconName::Edit, edit_name)
                .ghost()
                .disabled(busy)
                .clicked()
            {
                on(Action::Edit);
            }
        });
    });
}

enum Action {
    Play,
    Edit,
    Setup,
}

fn card(
    ui: &mut Ui<'_>,
    game: &GameSummary,
    view: CardView,
    cover: Option<&Bitmap>,
    mut on: impl FnMut(Action),
) -> bool {
    let CardView {
        theme,
        metrics,
        hovered,
        busy,
    } = view;
    let card = ui
        .container(
            Style::column()
                .w(metrics.width)
                .h(metrics.height)
                .p(CARD_PADDING)
                .gap(8)
                .bg(theme.surface)
                .border(1, theme.border)
                .rounded(theme.radius_lg)
                .shadow(12, 2, theme.shadow),
        )
        .hover(|style| style.border(1, theme.border_strong));
    let ((), response) = card.children_with_response(|ui| {
        ui.stack().w_fill().h(metrics.cover_height).children(|ui| {
            if let Some(bitmap) = cover {
                ui.image(bitmap)
                    .size(metrics.cover_width, metrics.cover_height);
            } else {
                ui.container(
                    Style::default()
                        .w_fill()
                        .h_fill()
                        .bg(theme.muted)
                        .rounded(theme.radius)
                        .justify_center()
                        .items_center(),
                )
                .children(|ui| {
                    ui.text(initials(&game.title)).text_size(36.0).muted();
                });
            }
            ui.row()
                .w_fill()
                .justify_end()
                .items_start()
                .children(|ui| {
                    ui.badge(locale::runner(game.runner));
                });
            if game.needs_setup {
                ui.row()
                    .w_fill()
                    .h_fill()
                    .justify_start()
                    .items_end()
                    .children(|ui| {
                        ui.badge(cpui::t!("badge-setup-needed"))
                            .warning()
                            .icon(IconName::Warning);
                    });
            }
            if hovered {
                ui.container(
                    Style::default()
                        .w_fill()
                        .h_fill()
                        .bg(Color::hex(0x000000).alpha(0.58))
                        .rounded(theme.radius)
                        .justify_center()
                        .items_center(),
                )
                .children(|ui| {
                    ui.row().gap(CONTROL_GAP).children(|ui| {
                        if game.needs_setup {
                            let name = cpui::t!("action-set-up-game", title = game.title.as_str());
                            if compact_icon_button(ui, IconName::Gear, name)
                                .primary()
                                .disabled(busy)
                                .clicked()
                            {
                                on(Action::Setup);
                            }
                        } else {
                            let name = cpui::t!("action-play-game", title = game.title.as_str());
                            if compact_icon_button(ui, IconName::Play, name)
                                .primary()
                                .disabled(busy)
                                .clicked()
                            {
                                on(Action::Play);
                            }
                        }
                        let name = cpui::t!("action-edit-game", title = game.title.as_str());
                        if compact_icon_button(ui, IconName::Edit, name)
                            .outline()
                            .disabled(busy)
                            .clicked()
                        {
                            on(Action::Edit);
                        }
                    });
                });
            }
        });
        ui.text(&game.title)
            .font_semibold()
            .truncate()
            .w_fill()
            .text_align(Align::Center);
    });

    if response.double_clicked() {
        if game.needs_setup {
            on(Action::Setup);
        } else {
            on(Action::Play);
        }
    }
    response.hovered()
}

fn visible_indices(
    snapshot: &gamemanager_api::Snapshot,
    search: &str,
    sort: LibrarySort,
) -> Vec<usize> {
    let query = search.trim().to_lowercase();
    let mut indices: Vec<usize> = snapshot
        .games
        .iter()
        .enumerate()
        .filter(|(_, game)| {
            query.is_empty()
                || game.title.to_lowercase().contains(&query)
                || game.entry.to_string_lossy().to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect();
    match sort {
        LibrarySort::Title => indices.sort_by_key(|index| snapshot.games[*index].title.clone()),
        LibrarySort::Added => indices.sort_by(|left, right| right.cmp(left)),
        LibrarySort::Runner => indices.sort_by_key(|index| {
            (
                locale::runner(snapshot.games[*index].runner).to_string(),
                snapshot.games[*index].title.clone(),
            )
        }),
    }
    indices
}

fn initials(title: &str) -> String {
    title
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: u64, title: &str, runner: gamemanager_api::RunnerKind) -> GameSummary {
        GameSummary {
            id,
            title: title.into(),
            root: format!("/games/{id}").into(),
            entry: format!("/games/{id}/game").into(),
            runner,
            command: None,
            arguments: Vec::new(),
            cover: None,
            cover_image: None,
            profile_id: format!("00000000-0000-4000-8000-{id:012}"),
            profile: format!("/data/profiles/{id}").into(),
            needs_setup: false,
            wine_prefix: None,
        }
    }

    fn snapshot() -> gamemanager_api::Snapshot {
        gamemanager_api::Snapshot {
            games: vec![
                game(1, "Zebra", gamemanager_api::RunnerKind::Native),
                game(2, "Alpha", gamemanager_api::RunnerKind::Umu),
            ],
            components: Vec::new(),
            wine: gamemanager_api::WineSummary {
                directory: "/data/wine".into(),
                ready: false,
            },
            wine_list: Vec::new(),
            python: gamemanager_api::PythonSummary {
                directory: "/data/python".into(),
                interpreter: "/data/python/bin/python".into(),
                version: "3.14".into(),
                uv_version: "0.13".into(),
                ready: false,
            },
            preferences: gamemanager_api::Preferences::default(),
            data_root: "/data".into(),
            log_path: "/data/logs/gamemanager.log".into(),
        }
    }

    #[test]
    fn sorting_and_search_use_indices_not_clones() {
        let snapshot = snapshot();
        let indices = visible_indices(&snapshot, "", LibrarySort::Title);
        assert_eq!(indices, [1, 0]);
        assert_eq!(visible_indices(&snapshot, "alph", LibrarySort::Added), [1]);
    }

    #[test]
    fn cards_keep_a_fixed_width_and_use_the_available_columns() {
        assert_eq!(card_metrics().width, 144.0);
        assert_eq!(card_columns(720.0), 4);
        assert_eq!(card_columns(1180.0), 7);
    }
}
