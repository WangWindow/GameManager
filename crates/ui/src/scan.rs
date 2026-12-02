//! Scan dialog: folder, options, and candidate selection before import.

mod options;

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{Icon, Sizable as _, StyledExt as _};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, px,
};

use gamemanager_api::{MAX_DEPTH, RunnerKind, ScanCandidate};
use gamemanager_ui_components::selection::Checkbox;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, Card, PathField, Spinner, Tone, badge, divider, empty_state,
};

use super::controls::runner_icon;
use super::forms::ExclusionDraft;
use super::shell::Desktop;

/// Adds one validated exclusion rule through the shared editor.
pub(super) fn add_exclusion(rules: &mut Vec<String>, typed: &str) -> Result<(), String> {
    options::add_exclusion(rules, typed)
}

/// Removes one exclusion rule through the shared editor.
pub(super) fn remove_exclusion(rules: &mut Vec<String>, index: usize) {
    options::remove_exclusion(rules, index);
}

/// Restores the built-in exclusion rules through the shared editor.
pub(super) fn reset_exclusions(rules: &mut Vec<String>) {
    options::reset_exclusions(rules);
}

/// Renders the shared itemized exclusion editor.
#[allow(clippy::too_many_arguments)]
pub(super) fn exclusions_editor(
    theme: &UiTheme,
    id: &'static str,
    rules: &[String],
    draft: &ExclusionDraft,
    busy: bool,
    action: Option<AnyElement>,
    on_add: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    on_remove: impl Fn(usize, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    options::exclusions_editor(theme, id, rules, draft, busy, action, on_add, on_remove)
}

/// A single step of the scan-depth control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DepthStep {
    Decrease,
    Increase,
}

type DepthHandler = Rc<dyn Fn(DepthStep, &mut gpui::Window, &mut gpui::App)>;

/// Moves a depth by one level without leaving `0..=MAX_DEPTH`.
pub(super) fn step_depth(current: usize, step: DepthStep) -> usize {
    match step {
        DepthStep::Decrease => current.saturating_sub(1),
        DepthStep::Increase => current.saturating_add(1).min(MAX_DEPTH),
    }
}

/// Whether a step would change the depth.
pub(super) fn can_step_depth(depth: usize, step: DepthStep) -> bool {
    step_depth(depth, step) != depth
}

/// A compact `− value +` control for the search depth.
///
/// Steps are relative so the owner can apply them to the authoritative
/// current value. The scan dialog keeps the change temporary; settings
/// persists it through the usual preference save path.
pub(super) fn depth_stepper(
    theme: &UiTheme,
    id: impl Into<gpui::ElementId>,
    depth: usize,
    busy: bool,
    aria_label: &'static str,
    on_step: impl Fn(DepthStep, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let id = id.into();
    let next_down = step_depth(depth, DepthStep::Decrease);
    let next_up = step_depth(depth, DepthStep::Increase);
    let down_enabled = !busy && can_step_depth(depth, DepthStep::Decrease);
    let up_enabled = !busy && can_step_depth(depth, DepthStep::Increase);
    let on_step: DepthHandler = Rc::new(on_step);
    let decrease = on_step.clone();
    let increase = on_step;

    gpui::div()
        .h_flex()
        .items_center()
        .flex_shrink_0()
        .rounded(px(theme.radius.control))
        .border_1()
        .border_color(theme.color.border.hsla())
        .bg(theme.color.surface.hsla())
        .overflow_hidden()
        .child(
            AppButton::new((id.clone(), "decrease"))
                .icon(IconName::Minus)
                .small()
                .disabled(!down_enabled)
                .tooltip(if down_enabled {
                    "One level shallower"
                } else if busy {
                    "Unavailable while busy"
                } else {
                    "Shallowest depth"
                })
                .aria_label(format!("Decrease {aria_label} from {depth} to {next_down}"))
                .on_click(move |_, window, cx| decrease(DepthStep::Decrease, window, cx)),
        )
        .child(
            gpui::div()
                .h_flex()
                .items_center()
                .justify_center()
                .min_w(px(32.0))
                .h(px(24.0))
                .text_size(px(theme.text.body))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if busy {
                    theme.color.text_tertiary.hsla()
                } else {
                    theme.color.text.hsla()
                })
                .id((id.clone(), "value"))
                .role(gpui::Role::Label)
                .aria_value(format!("{aria_label}: {depth}"))
                .child(depth.to_string()),
        )
        .child(
            AppButton::new((id, "increase"))
                .icon(IconName::Plus)
                .small()
                .disabled(!up_enabled)
                .tooltip(if up_enabled {
                    "One level deeper"
                } else if busy {
                    "Unavailable while busy"
                } else {
                    "Deepest depth"
                })
                .aria_label(format!("Increase {aria_label} from {depth} to {next_up}"))
                .on_click(move |_, window, cx| increase(DepthStep::Increase, window, cx)),
        )
        .into_any_element()
}

fn field_label(theme: &UiTheme, text: &'static str) -> gpui::Div {
    gpui::div()
        .text_size(px(theme.text.caption))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.color.text_secondary.hsla())
        .child(text)
}

fn scanning_state(theme: &UiTheme) -> AnyElement {
    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .py(px(theme.space.xl))
        .rounded(px(theme.radius.card))
        .border_1()
        .border_dashed()
        .border_color(theme.color.border.hsla())
        .child(Spinner::new().small().color(theme.color.accent.hsla()))
        .child(
            gpui::div()
                .text_size(px(theme.text.label))
                .text_color(theme.color.text_secondary.hsla())
                .child("Scanning folder…"),
        )
        .into_any_element()
}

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
        .disabled(busy || !has_directory)
        .on_click(move |_, window, cx| {
            scan_entity.update(cx, |this, cx| this.start_scan(window, cx));
        });
    let folder_row = gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(6.0))
        .child(gpui::div().flex_1().min_w_0().child(folder_field))
        .child(scan_button);

    let depth_entity = view.clone();
    let depth = depth_stepper(
        theme,
        "scan-depth",
        scan.depth,
        busy,
        "scan depth",
        move |step, _, cx| {
            depth_entity.update(cx, |this, cx| {
                if let Some(scan) = this.scan.as_mut() {
                    scan.depth = step_depth(scan.depth, step);
                }
                cx.notify();
            });
        },
    );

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

    let compact_options = gpui::div()
        .h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(px(theme.space.lg))
        .child(
            gpui::div()
                .h_flex()
                .items_center()
                .gap(px(8.0))
                .child(field_label(theme, "Depth"))
                .child(depth),
        )
        .child(
            gpui::div()
                .h_flex()
                .items_center()
                .gap(px(8.0))
                .child(field_label(theme, "Preferred entry"))
                .child(preferred),
        );

    let add_exclusion_entity = view.clone();
    let remove_exclusion_entity = view.clone();
    let exclusions = exclusions_editor(
        theme,
        "scan-exclusions",
        &scan.exclude,
        &scan.exclude_draft,
        busy,
        None,
        move |window, cx| {
            add_exclusion_entity.update(cx, |this, cx| {
                if let Some(scan) = this.scan.as_mut() {
                    let typed = scan.exclude_draft.input.read(cx).value().trim().to_owned();
                    match add_exclusion(&mut scan.exclude, &typed) {
                        Ok(()) => scan.exclude_draft.clear(window, cx),
                        Err(message) => scan.exclude_draft.error = Some(message),
                    }
                }
                cx.notify();
            });
        },
        move |index, _window, cx| {
            remove_exclusion_entity.update(cx, |this, cx| {
                if let Some(scan) = this.scan.as_mut() {
                    remove_exclusion(&mut scan.exclude, index);
                    scan.exclude_draft.error = None;
                }
                cx.notify();
            });
        },
    );

    let save_entity = view.clone();
    let save_row = gpui::div().h_flex().w_full().justify_end().child(
        AppButton::new("scan-save-defaults")
            .label("Save as defaults")
            .small()
            .ghost()
            .disabled(busy)
            .on_click(move |_, window, cx| {
                save_entity.update(cx, |this, cx| this.save_scan_defaults(window, cx));
            }),
    );

    let setup = Card::new()
        .padding(px(0.0))
        .child(
            gpui::div()
                .v_flex()
                .w_full()
                .child(gpui::div().p(px(theme.space.md)).child(folder_row))
                .child(divider(theme))
                .child(
                    gpui::div()
                        .px(px(theme.space.md))
                        .py(px(theme.space.sm))
                        .child(compact_options),
                )
                .child(divider(theme))
                .child(gpui::div().p(px(theme.space.md)).child(exclusions))
                .child(divider(theme))
                .child(
                    gpui::div()
                        .px(px(theme.space.md))
                        .py(px(theme.space.sm))
                        .child(save_row),
                ),
        )
        .into_any_element();

    let mut body = gpui::div().v_flex().w_full().gap(px(14.0)).child(setup);

    if !scan.scanned && scan.scanning {
        body = body.child(scanning_state(theme));
    } else if !scan.scanned {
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
        let eligible = selectable_count(&scan.candidates);
        let all_selected = all_selectable_selected(&scan.candidates, &scan.selected);
        let select_entity = view.clone();
        let select_all = Checkbox::new("scan-select-all")
            .label(format!("Select all · {eligible}"))
            .checked(all_selected)
            .disabled(busy || eligible == 0)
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
        let results_header = gpui::div()
            .h_flex()
            .w_full()
            .items_center()
            .gap(px(8.0))
            .child(
                gpui::div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme.text.label))
                    .text_color(theme.color.text_secondary.hsla())
                    .child(scan_summary(&scan.candidates, &scan.selected)),
            )
            .child(select_all);

        let mut results = gpui::div()
            .v_flex()
            .w_full()
            .gap(px(8.0))
            .child(results_header);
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
        body = body.child(results);
    }
    body.into_any_element()
}

/// Number of candidates a bulk selection can change.
pub(super) fn selectable_count(candidates: &[ScanCandidate]) -> usize {
    candidates
        .iter()
        .filter(|candidate| !candidate.duplicate)
        .count()
}

/// Whether every selectable candidate is selected; an empty list is never "all".
pub(super) fn all_selectable_selected(candidates: &[ScanCandidate], selected: &[bool]) -> bool {
    let mut any = false;
    for (index, candidate) in candidates.iter().enumerate() {
        if candidate.duplicate {
            continue;
        }
        any = true;
        if !selected.get(index).copied().unwrap_or(false) {
            return false;
        }
    }
    any
}

/// A compact line for found, selected, and already-imported counts.
pub(super) fn scan_summary(candidates: &[ScanCandidate], selected: &[bool]) -> String {
    let found = candidates.len();
    let imported = candidates
        .iter()
        .filter(|candidate| candidate.duplicate)
        .count();
    let selected = candidates
        .iter()
        .enumerate()
        .filter(|(index, candidate)| {
            !candidate.duplicate && selected.get(*index).copied().unwrap_or(false)
        })
        .count();
    let mut summary = format!("{found} found · {selected} selected");
    if imported > 0 {
        summary.push_str(&format!(" · {imported} already imported"));
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_steps_move_one_level_within_bounds() {
        assert_eq!(step_depth(4, DepthStep::Decrease), 3);
        assert_eq!(step_depth(4, DepthStep::Increase), 5);
        assert_eq!(step_depth(1, DepthStep::Decrease), 0);
        assert_eq!(step_depth(MAX_DEPTH - 1, DepthStep::Increase), MAX_DEPTH);
    }

    #[test]
    fn depth_steps_clamp_at_both_ends() {
        assert_eq!(step_depth(0, DepthStep::Decrease), 0);
        assert_eq!(step_depth(MAX_DEPTH, DepthStep::Increase), MAX_DEPTH);
        assert!(!can_step_depth(0, DepthStep::Decrease));
        assert!(!can_step_depth(MAX_DEPTH, DepthStep::Increase));
    }

    #[test]
    fn depth_steps_are_available_inside_the_range() {
        assert!(can_step_depth(0, DepthStep::Increase));
        assert!(can_step_depth(MAX_DEPTH, DepthStep::Decrease));
        assert!(can_step_depth(4, DepthStep::Decrease));
        assert!(can_step_depth(4, DepthStep::Increase));
    }
}
