//! Shared layout grammar for the desktop.
//!
//! The values follow the reference study of winc's interface: one compact top
//! bar, a single navigation row, grouped cards, a quiet status bar, and a small
//! set of gaps. Sizes are logical pixels; text and control heights still come
//! from CPUI's theme so system text scaling keeps working.

use cpui::Ui;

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

/// Draws the standard page title and one-line description.
pub(crate) fn page_header(ui: &mut Ui<'_>, title: &str, description: &str) {
    ui.column().w_fill().gap(2).children(|ui| {
        ui.heading(title);
        ui.text(description).text_sm().muted();
    });
}

/// Draws the small label above a group of settings or rows.
pub(crate) fn section_label(ui: &mut Ui<'_>, text: &str) {
    ui.text(text).text_sm().muted();
}

/// Draws a label-and-control row, with the control aligned to the right.
pub(crate) fn setting_row(
    ui: &mut Ui<'_>,
    title: &str,
    description: Option<&str>,
    control: impl FnOnce(&mut Ui<'_>),
) {
    ui.row()
        .w_fill()
        .items_center()
        .gap(ROW_GAP)
        .py(ROW_PADDING_Y)
        .children(|ui| {
            ui.column().gap(2).w_fill().children(|ui| {
                ui.text(title);
                if let Some(description) = description {
                    ui.text(description).text_sm().muted();
                }
            });
            control(ui);
        });
}
