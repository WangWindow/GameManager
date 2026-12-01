//! Scan dialog: folder, options, and candidate selection before import.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::button::Button;
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Sizable as _, StyledExt as _,
};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, px,
};

use gamemanager_api::RunnerKind;
use gamemanager_ui_components::form_controls::TextArea;
use gamemanager_ui_components::navigation::{DropdownMenu as _, PopupMenuItem};
use gamemanager_ui_components::selection::Checkbox;
use gamemanager_ui_components::setting_row;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, Card, PathField, SectionHeader, Tone, badge, empty_state, hint,
};

use super::controls::runner_icon;
use super::shell::Desktop;

pub(super) fn scan_content(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let Some(scan) = &app.scan else {
        return gpui::div().into_any_element();
    };
    let busy = app.busy();
    let has_directory = scan.directory.is_some();

    let mut folder_field = PathField::new(&scan.directory_field)
        .aria_label("Folder to scan")
        .disabled(busy);
    if let Some(directory) = &scan.directory {
        folder_field = folder_field.reveal(directory);
    }
    let browse_entity = view.clone();
    let folder_field = folder_field.on_browse(move |_, window, cx| {
        browse_entity.update(cx, |this, cx| this.choose_scan_folder(window, cx));
    });
    let scan_entity = view.clone();
    let scan_button = AppButton::new("scan-rescan")
        .label(if scan.scanned { "Rescan" } else { "Scan" })
        .icon(IconName::Search)
        .primary()
        .small()
        .disabled(busy || !has_directory)
        .on_click(move |_, window, cx| {
            scan_entity.update(cx, |this, cx| this.start_scan(window, cx));
        });
    let folder = Card::new()
        .child(
            SectionHeader::new("Folder")
                .description("Discovery is read-only. Nothing is imported until you choose it."),
        )
        .child(folder_field)
        .child(gpui::div().h_flex().justify_end().child(scan_button))
        .into_any_element();

    let depth_entity = view.clone();
    let depth_value = scan.depth;
    let depth = Button::new("scan-depth")
        .label(depth_value.to_string())
        .dropdown_caret(true)
        .outline()
        .small()
        .disabled(busy)
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for value in (0..=8).chain([12, 16]) {
                let entity = depth_entity.clone();
                menu = menu.item(PopupMenuItem::new(value.to_string()).on_click(
                    move |_, _, cx| {
                        entity.update(cx, |this, cx| {
                            if let Some(scan) = this.scan.as_mut() {
                                scan.depth = value;
                            }
                            cx.notify();
                        });
                    },
                ));
            }
            menu
        });

    let mut preferred = gpui::div().h_flex().gap(px(3.0));
    for (index, kind) in [RunnerKind::Native, RunnerKind::Nwjs, RunnerKind::Umu]
        .into_iter()
        .enumerate()
    {
        let entity = view.clone();
        let selected = scan.preferred == kind;
        preferred = preferred.child(
            AppButton::new(("scan-preferred", index))
                .label(kind.label())
                .icon(runner_icon(kind))
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| {
                        if let Some(scan) = this.scan.as_mut() {
                            scan.preferred = kind;
                        }
                        cx.notify();
                    });
                }),
        );
    }

    let save_entity = view.clone();
    let options = Card::new()
        .child(SectionHeader::new("Options"))
        .child(setting_row(
            theme,
            "Depth",
            Some("How many folder levels to search"),
            depth,
        ))
        .child(setting_row(
            theme,
            "Preferred entry",
            Some("Ranks alternatives when several are found"),
            preferred,
        ))
        .child(
            gpui::div()
                .v_flex()
                .w_full()
                .gap(px(5.0))
                .child(
                    gpui::div()
                        .text_size(px(theme.text.caption))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.color.text_secondary.hsla())
                        .child("Exclude expressions · one per line"),
                )
                .child(
                    TextArea::new(&scan.exclusions)
                        .aria_label("Exclude expressions")
                        .disabled(busy),
                ),
        )
        .child(
            gpui::div().h_flex().justify_end().child(
                AppButton::new("scan-save-defaults")
                    .label("Save as defaults")
                    .small()
                    .ghost()
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        save_entity.update(cx, |this, cx| this.save_scan_defaults(window, cx));
                    }),
            ),
        )
        .into_any_element();

    let mut body = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(14.0))
        .child(folder)
        .child(options);

    if !scan.scanned {
        body = body.child(empty_state(
            theme,
            IconName::FolderSearch,
            "Choose a folder to begin",
            "GameManager finds executables, NW.js packages, HTML documents, and Windows programs.",
            None,
        ));
    } else if scan.candidates.is_empty() {
        body = body.child(empty_state(
            theme,
            IconName::Search,
            "No games found",
            "Try another folder or increase the search depth.",
            None,
        ));
    } else {
        let all_selected = scan
            .candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| !candidate.duplicate)
            .all(|(index, _)| scan.selected.get(index).copied().unwrap_or(false));
        let select_entity = view.clone();
        let select_all = Checkbox::new("scan-select-all")
            .label(format!("Select all · {}", scan.candidates.len()))
            .checked(all_selected)
            .disabled(busy)
            .on_change(move |checked, _, cx| {
                select_entity.update(cx, |this, cx| {
                    if let Some(scan) = this.scan.as_mut() {
                        for (index, candidate) in scan.candidates.iter().enumerate() {
                            if !candidate.duplicate
                                && let Some(selected) = scan.selected.get_mut(index)
                            {
                                *selected = *checked;
                            }
                        }
                    }
                    cx.notify();
                });
            });

        let mut results = gpui::div().v_flex().w_full().gap(px(8.0)).child(select_all);
        for (index, candidate) in scan.candidates.iter().enumerate() {
            let selected = scan.selected.get(index).copied().unwrap_or(false);
            let chosen = scan.entry.get(index).copied().unwrap_or(0);
            let duplicate = candidate.duplicate;
            let select_entity = view.clone();
            let mut row = gpui::div()
                .v_flex()
                .w_full()
                .gap(px(7.0))
                .p(px(12.0))
                .rounded(px(theme.radius.control))
                .border_1()
                .border_color(if selected && !duplicate {
                    theme.color.accent.hsla()
                } else {
                    theme.color.border_subtle.hsla()
                })
                .bg(if selected && !duplicate {
                    theme.color.accent_soft.hsla()
                } else {
                    theme.color.surface.hsla()
                });
            let mut heading = gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    Checkbox::new(("scan-select", index))
                        .label(candidate.title.clone())
                        .checked(selected)
                        .disabled(duplicate || busy)
                        .on_change(move |checked, _, cx| {
                            select_entity.update(cx, |this, cx| {
                                if let Some(scan) = this.scan.as_mut()
                                    && let Some(selected) = scan.selected.get_mut(index)
                                {
                                    *selected = *checked;
                                }
                                cx.notify();
                            });
                        }),
                )
                .child(gpui::div().flex_1());
            if duplicate {
                heading = heading.child(badge(theme, Tone::Warning, "Imported"));
            }
            row = row.child(heading).child(
                gpui::div()
                    .h_flex()
                    .pl(px(24.0))
                    .items_center()
                    .gap(px(5.0))
                    .child(
                        Icon::new(IconName::Folder)
                            .size(px(13.0))
                            .text_color(theme.color.text_tertiary.hsla()),
                    )
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme.text.caption))
                            .text_color(theme.color.text_secondary.hsla())
                            .child(candidate.root.display().to_string()),
                    ),
            );
            if !duplicate {
                let mut alternatives = gpui::div().h_flex().flex_wrap().gap(px(4.0));
                for (entry_index, entry) in candidate.entries.iter().enumerate() {
                    let label = format!(
                        "{} · {}",
                        entry.runner.label(),
                        entry.path.file_name().unwrap_or_default().to_string_lossy()
                    );
                    let entity = view.clone();
                    let selected_entry = chosen == entry_index;
                    alternatives = alternatives.child(
                        AppButton::new(("scan-entry", index * 32 + entry_index))
                            .label(label)
                            .icon(runner_icon(entry.runner))
                            .small()
                            .selected(selected_entry)
                            .when(selected_entry, |button| button.secondary())
                            .when(!selected_entry, |button| button.ghost())
                            .disabled(busy)
                            .on_click(move |_, _, cx| {
                                entity.update(cx, |this, cx| {
                                    if let Some(scan) = this.scan.as_mut()
                                        && let Some(entry) = scan.entry.get_mut(index)
                                    {
                                        *entry = entry_index;
                                    }
                                    cx.notify();
                                });
                            }),
                    );
                }
                row = row.child(gpui::div().pl(px(24.0)).child(alternatives));
            }
            results = results.child(row);
        }
        body = body.child(hint(theme, "Selected games are added to the library."));
        body = body.child(results);
    }
    body.into_any_element()
}
