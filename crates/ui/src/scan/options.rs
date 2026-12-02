//! Itemized scan-exclusion editing shared by settings and the scan dialog.

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{Icon, StyledExt as _};
use gamemanager_ui_kit::backend::{
    AnyElement, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};

use gamemanager_api::{MAX_EXCLUSIONS, ScanOptions};
use gamemanager_ui_components::AppButton;
use gamemanager_ui_components::composition::scroll_area;
use gamemanager_ui_components::form_controls::TextInput;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};

use crate::forms::ExclusionDraft;

type AddHandler = Rc<dyn Fn(&mut gpui::Window, &mut gpui::App)>;
type RemoveHandler = Rc<dyn Fn(usize, &mut gpui::Window, &mut gpui::App)>;

/// Adds a trimmed rule, rejecting blank, duplicate, over-limit, or invalid input.
pub(super) fn add_exclusion(rules: &mut Vec<String>, typed: &str) -> Result<(), String> {
    let rule = typed.trim();
    if rule.is_empty() {
        return Err("Enter a rule first.".into());
    }
    if rules.iter().any(|existing| existing == rule) {
        return Err("That rule is already in the list.".into());
    }
    if rules.len() >= MAX_EXCLUSIONS {
        return Err(format!("The list is full ({MAX_EXCLUSIONS} rules)."));
    }
    if ScanOptions::validate_exclusion(rule).is_err() {
        return Err("Enter a valid regular expression.".into());
    }
    rules.push(rule.to_owned());
    Ok(())
}

/// Removes one rule while keeping the remaining order; a stale index is ignored.
pub(super) fn remove_exclusion(rules: &mut Vec<String>, index: usize) {
    if index < rules.len() {
        rules.remove(index);
    }
}

/// Replaces every custom rule with the built-in scheme.
pub(super) fn reset_exclusions(rules: &mut Vec<String>) {
    *rules = ScanOptions::default().exclude;
}

/// Renders ordered rules with a single-line draft row and an inline error.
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
    let on_add: AddHandler = Rc::new(on_add);
    let on_remove: RemoveHandler = Rc::new(on_remove);

    let mut header = gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(6.0))
        .child(
            Icon::new(IconName::Regex)
                .size(px(13.0))
                .text_color(theme.color.text_tertiary.hsla()),
        )
        .child(
            gpui::div()
                .text_size(px(theme.text.caption))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.color.text_secondary.hsla())
                .child("Exclusions"),
        )
        .child(gpui::div().flex_1());
    if let Some(action) = action {
        header = header.child(action);
    }

    // The support line doubles as the error slot so feedback never shifts
    // the rules or the input below it.
    let (support_text, support_color) = match &draft.error {
        Some(error) => (error.clone(), theme.color.danger.hsla()),
        None => (
            "Regular expressions matched against relative paths.".into(),
            theme.color.text_tertiary.hsla(),
        ),
    };
    let support = gpui::div()
        .w_full()
        .h(px(17.0))
        .truncate()
        .text_size(px(theme.text.caption))
        .line_height(px(17.0))
        .text_color(support_color)
        .child(support_text)
        .into_any_element();

    let mut rows = gpui::div().v_flex().w_full().gap(px(4.0));
    if rules.is_empty() {
        rows = rows.child(
            gpui::div()
                .w_full()
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(theme.radius.control))
                .border_1()
                .border_dashed()
                .border_color(theme.color.border_subtle.hsla())
                .text_size(px(theme.text.caption))
                .text_color(theme.color.text_tertiary.hsla())
                .child("No rules. This scan will not skip any folders."),
        );
    } else {
        for (index, rule) in rules.iter().enumerate() {
            let remove = on_remove.clone();
            rows = rows.child(
                gpui::div()
                    .h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(4.0))
                    .h(px(28.0))
                    .pl(px(8.0))
                    .pr(px(2.0))
                    .rounded(px(theme.radius.control))
                    .border_1()
                    .border_color(theme.color.border_subtle.hsla())
                    .bg(theme.color.surface_alt.hsla())
                    .child(
                        gpui::div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family("monospace")
                            .text_size(px(theme.text.caption))
                            .text_color(theme.color.text_secondary.hsla())
                            .child(rule.clone()),
                    )
                    .child(
                        AppButton::new((id, index))
                            .icon(IconName::X)
                            .small()
                            .tooltip("Remove rule")
                            .aria_label(format!("Remove exclusion rule {}", index + 1))
                            .disabled(busy)
                            .on_click(move |_, window, cx| remove(index, window, cx)),
                    ),
            );
        }
    }
    let rules_list = scroll_area(SharedString::from(format!("{id}-rules")))
        .max_h(px(132.0))
        .child(rows);

    let add = on_add;
    let add_row = gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(6.0))
        .child(
            gpui::div().flex_1().min_w_0().child(
                TextInput::new(&draft.input)
                    .aria_label("New exclusion rule")
                    .disabled(busy),
            ),
        )
        .child(
            AppButton::new(SharedString::from(format!("{id}-add")))
                .label("Add")
                .icon(IconName::Plus)
                .outline()
                .disabled(busy)
                .on_click(move |_, window, cx| add(window, cx)),
        );

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(6.0))
        .child(header)
        .child(support)
        .child(rules_list)
        .child(add_row)
        .into_any_element()
}
