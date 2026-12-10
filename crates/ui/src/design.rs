//! Shared layout grammar for the desktop.
//!
//! The values follow the reference study of winc's interface: one compact top
//! bar, a single navigation row, grouped cards, a quiet status bar, and a small
//! set of gaps. Sizes are logical pixels; text and control heights still come
//! from CPUI's theme so system text scaling keeps working.
//!
//! Controls use two intentional CPUI size tiers: compact 24-pixel icon actions
//! in headers and dense lists, and the default 32-pixel controls in form and
//! setting rows. A row reserves the medium height so selects, switches and
//! steppers share one optical baseline.

use cpui::{Button, Element, IconName, Ui};

/// Horizontal window inset for the top bar, navigation row, page body and
/// status bar.
pub(crate) const WINDOW_MARGIN: f32 = 12.0;
/// Height of the top bar, which also acts as the title bar.
pub(crate) const TOP_BAR_HEIGHT: f32 = 40.0;
/// Height of the search / management-tab row below the top bar.
pub(crate) const NAV_BAR_HEIGHT: f32 = 40.0;
/// Height of the status bar.
pub(crate) const STATUS_BAR_HEIGHT: f32 = 26.0;
/// Padding around a page body.
pub(crate) const PAGE_PADDING: f32 = 16.0;
/// Gap between page sections and between cards.
pub(crate) const SECTION_GAP: f32 = 12.0;
/// Gap between a label and its control, or between inline controls.
pub(crate) const ROW_GAP: f32 = 8.0;
/// Gap between compact action buttons.
pub(crate) const CONTROL_GAP: f32 = 4.0;
/// Vertical padding inside a row in a grouped card.
pub(crate) const ROW_PADDING_Y: f32 = 6.0;
/// Width of the label column in the editor's field rows.
pub(crate) const FORM_LABEL_WIDTH: f32 = 128.0;
/// Minimum height of a setting row with a title and one description line.
pub(crate) const SETTING_ROW_HEIGHT: f32 = 54.0;

/// A compact icon action: the label is the accessible name and is not drawn.
///
/// Use this in headers and dense rows, where a word would crowd the content.
/// Every icon-only action must carry a concrete hover label.
pub(crate) fn compact_icon_button<'u, 'a>(
    ui: &'u mut Ui<'a>,
    icon: IconName,
    name: impl std::fmt::Display,
) -> Element<'u, 'a, Button> {
    let name = name.to_string();
    ui.button(&name)
        .icon(icon)
        .small()
        .icon_only()
        .aria_label(&name)
        .tooltip(&name)
}

/// An icon action at the default control height, for a field or setting row.
///
/// It aligns with text inputs and selects, and keeps the same accessible name
/// and hover label contract as [`compact_icon_button`].
pub(crate) fn control_icon_button<'u, 'a>(
    ui: &'u mut Ui<'a>,
    icon: IconName,
    name: impl std::fmt::Display,
) -> Element<'u, 'a, Button> {
    let name = name.to_string();
    ui.button(&name)
        .icon(icon)
        .icon_only()
        .aria_label(&name)
        .tooltip(&name)
}

/// Draws a `Parent > Current` breadcrumb with a one-line description.
pub(crate) fn breadcrumb(
    ui: &mut Ui<'_>,
    parent: impl std::fmt::Display,
    current: impl std::fmt::Display,
    description: impl std::fmt::Display,
) {
    let theme = ui.theme();
    let description = description.to_string();
    ui.column().w_fill().gap(2).children(|ui| {
        ui.row().items_center().gap(6).children(|ui| {
            ui.text(parent).text_sm().muted();
            ui.icon(IconName::ChevronRight)
                .size(theme.font_size_sm)
                .text_color(theme.muted_foreground);
            ui.text(current).font_semibold();
        });
        if !description.is_empty() {
            ui.text(&description).text_sm().muted();
        }
    });
}

/// Draws the small label above a group of settings or rows.
pub(crate) fn section_label(ui: &mut Ui<'_>, text: impl std::fmt::Display) {
    ui.text(text).text_sm().muted();
}

/// Draws a label-and-control row, with the control aligned to the right.
///
/// The control rail reserves CPUI's medium control height, so a select, a
/// stepper and a switch sit on one baseline even though their own heights
/// differ.
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    title: impl std::fmt::Display,
    description: Option<impl std::fmt::Display>,
    control: impl FnOnce(&mut Ui<'_>),
) {
    let control_height = ui.theme().control_height;
    ui.row()
        .w_fill()
        .min_h(SETTING_ROW_HEIGHT)
        .items_center()
        .gap(ROW_GAP)
        .children(|ui| {
            ui.column().gap(2).w_fill().children(|ui| {
                ui.text(title);
                if let Some(description) = description {
                    ui.text(description).text_sm().muted();
                }
            });
            ui.row()
                .h(control_height)
                .items_center()
                .justify_end()
                .gap(ROW_GAP)
                .children(control);
        });
}

/// Draws a labelled field whose description is a tooltip instead of a second
/// visible line.
///
/// The editor is dense, so the label column is fixed and every control starts
/// on the same vertical edge.
pub(crate) fn field_row(
    ui: &mut Ui<'_>,
    label: impl std::fmt::Display,
    description: Option<impl std::fmt::Display>,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row()
        .w_fill()
        .items_center()
        .gap(ROW_GAP)
        .py(ROW_PADDING_Y)
        .children(|ui| {
            ui.column().w(FORM_LABEL_WIDTH).children(|ui| {
                let label = ui.text(label);
                if let Some(description) = description {
                    label.tooltip(description);
                }
            });
            ui.column().w_fill().gap(CONTROL_GAP).children(control);
        });
}
