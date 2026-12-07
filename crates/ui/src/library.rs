//! Library cards, search results, and the add tile.

use cpui::{Align, Bitmap, Color, IconName, Style, Ui};

use gamemanager_api::{GameSummary, LibrarySort};

use crate::app::GameManager;
use crate::design::{CONTROL_GAP, PAGE_PADDING, SECTION_GAP};

const GAP: f32 = SECTION_GAP;
const CARD_PADDING: f32 = 12.0;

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

fn card_metrics(size: gamemanager_api::CardSize) -> CardMetrics {
    // Portrait covers, like Playnite's grid. The decoded cover is 3:4.
    let (width, height, cover_width, cover_height) = match size {
        gamemanager_api::CardSize::Small => (168.0, 244.0, 144.0, 192.0),
        gamemanager_api::CardSize::Medium => (216.0, 308.0, 192.0, 256.0),
        gamemanager_api::CardSize::Large => (264.0, 372.0, 240.0, 320.0),
    };
    CardMetrics {
        width,
        height,
        cover_width,
        cover_height,
    }
}

/// Shows the library as a responsive card grid with a final add tile.
pub(crate) fn library(app: &mut GameManager, ui: &mut Ui<'_>) {
    let theme = ui.theme();
    let busy = app.busy.is_some();
    let Some(snapshot) = app.snapshot.as_ref() else {
        ui.column().w_fill().h_fill().p(16).children(|ui| {
            ui.empty("Loading library…")
                .icon(IconName::Refresh)
                .description("Reading your games.");
        });
        return;
    };
    let indices = visible_indices(snapshot, &app.search, app.sort);
    let metrics = card_metrics(app.card_size);
    let covers = &app.covers;
    let hovered_game = app.hovered_game;
    let mut next_hovered = None;
    let mut add = false;
    let mut retry = false;
    let mut play = None;
    let mut edit = None;
    let mut remove = None;
    let mut log = None;
    let mut setup = false;

    ui.column()
        .w_fill()
        .h_fill()
        .p(PAGE_PADDING)
        .gap(SECTION_GAP)
        .children(|ui| {
            if let Some(error) = app.error.clone() {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.alert(error).danger().title("Could not refresh library");
                    if ui.button("Retry").outline().small().clicked() {
                        retry = true;
                    }
                });
            }

            if indices.is_empty() {
                ui.empty("No games yet")
                    .icon(IconName::Play)
                    .description("Add a game to start building your library.")
                    .children(|ui| {
                        if ui.button("Add game").primary().clicked() {
                            add = true;
                        }
                    });
            } else {
                let width = ui.window_size().0;
                let columns = ((width - 2.0 * PAGE_PADDING + GAP) / (metrics.width + GAP))
                    .floor()
                    .clamp(1.0, 6.0) as usize;
                let rows = (indices.len() + 1).div_ceil(columns);
                ui.list(rows)
                    .row_height(metrics.height)
                    .fill()
                    .show(|ui, row| {
                        ui.row().w_fill().gap(GAP).items_start().children(|ui| {
                            for column in 0..columns {
                                let index = row * columns + column;
                                if let Some(&game_index) = indices.get(index) {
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
                                                Action::Remove => remove = Some(game.id),
                                                Action::Log => log = Some(game.id),
                                                Action::Setup => setup = true,
                                            },
                                        );
                                        if hovered {
                                            next_hovered = Some(game.id);
                                        }
                                    });
                                } else if index == indices.len() {
                                    ui.card().w(metrics.width).h(metrics.height).children(|ui| {
                                        ui.column()
                                            .w_fill()
                                            .h_fill()
                                            .justify_center()
                                            .items_center()
                                            .children(|ui| {
                                                if ui
                                                    .button("Add game")
                                                    .icon(IconName::Plus)
                                                    .outline()
                                                    .clicked()
                                                {
                                                    add = true;
                                                }
                                            });
                                    });
                                }
                            }
                        });
                    });
            }
        });

    app.hovered_game = next_hovered;

    if let Some(id) = play {
        app.start_launch(id);
    }
    if let Some(id) = edit {
        app.open_editor(ui, Some(id));
    }
    if let Some(id) = remove {
        app.remove_id = Some(id);
        ui.open_dialog("remove");
    }
    if let Some(id) = log {
        app.reveal_launch_log(id, ui);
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

enum Action {
    Play,
    Edit,
    Remove,
    Log,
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
                    ui.badge(game.runner.label());
                });
            if game.needs_setup {
                ui.row()
                    .w_fill()
                    .h_fill()
                    .justify_start()
                    .items_end()
                    .children(|ui| {
                        ui.badge("Setup needed").warning().icon(IconName::Warning);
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
                            if ui
                                .button("Set up")
                                .small()
                                .icon(IconName::Gear)
                                .primary()
                                .icon_only()
                                .tooltip("Set up")
                                .disabled(busy)
                                .clicked()
                            {
                                on(Action::Setup);
                            }
                        } else if ui
                            .button("Play")
                            .small()
                            .icon(IconName::Play)
                            .primary()
                            .icon_only()
                            .tooltip("Play")
                            .disabled(busy)
                            .clicked()
                        {
                            on(Action::Play);
                        }
                        if ui
                            .button("Edit")
                            .small()
                            .outline()
                            .icon(IconName::Edit)
                            .icon_only()
                            .tooltip("Edit game")
                            .disabled(busy)
                            .clicked()
                        {
                            on(Action::Edit);
                        }
                        if ui
                            .button("Log")
                            .small()
                            .outline()
                            .icon(IconName::FileText)
                            .icon_only()
                            .tooltip("Open launch log")
                            .clicked()
                        {
                            on(Action::Log);
                        }
                        if ui
                            .button("Remove")
                            .small()
                            .outline()
                            .icon(IconName::Trash)
                            .icon_only()
                            .tooltip("Remove from library")
                            .disabled(busy)
                            .clicked()
                        {
                            on(Action::Remove);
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
                snapshot.games[*index].runner.label().to_owned(),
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
}
