//! Focused checks for the project's form and selection adapters.

use gamemanager_ui_components::form_controls::{Field, NativeSelect};
use gamemanager_ui_components::selection::{RadioGroup, ToggleGroup};

#[test]
fn field_keeps_label_description_error_and_required_state() {
    let field = Field::new()
        .label("Email")
        .description("We only use this for sign-in.")
        .required(true);
    assert_eq!(field.label_text(), Some("Email"));
    assert_eq!(
        field.description_text(),
        Some("We only use this for sign-in.")
    );
    assert_eq!(field.error_text(), None);
    assert!(field.is_required());

    let invalid = field.error("Enter a valid address.");
    assert_eq!(invalid.error_text(), Some("Enter a valid address."));
}

#[test]
fn native_select_collects_items_and_reports_the_selected_value() {
    let select = NativeSelect::new("format")
        .placeholder("Choose a format")
        .items(["Markdown", "HTML", "Plain text"])
        .value("HTML")
        .accessibility_label("Export format");
    assert_eq!(select.item_count(), 3);
    assert_eq!(
        select.selected_value().map(|value| value.as_ref()),
        Some("HTML")
    );
}

#[test]
fn toggle_group_keeps_item_and_check_state_in_sync() {
    let group = ToggleGroup::new("alignment")
        .item("Left")
        .item("Center")
        .item("Right")
        .checked([false, true, false])
        .single()
        .segmented();
    assert_eq!(group.len(), 3);
    assert!(!group.is_empty());
    assert_eq!(group.checked_state(), &[false, true, false]);
}

#[test]
fn radio_group_reports_its_selection_without_duplicating_gpui_state() {
    let group = RadioGroup::new("mode")
        .items(["Auto", "Light", "Dark"])
        .selected_index(2)
        .horizontal();
    assert_eq!(group.item_count(), 3);
    assert_eq!(group.selected(), Some(2));
}
