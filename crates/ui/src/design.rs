//! Shared layout grammar for the desktop.
//!
//! The values follow the reference study of winc's interface: one compact top
//! bar, a single navigation row, grouped cards, a quiet status bar, and a small
//! set of gaps. Sizes are logical pixels; text and control heights still come
//! from CPUI's theme so system text scaling keeps working.

use cpui::{Style, Ui};
use gamemanager_api::{MAX_CARD_WIDTH, MIN_CARD_WIDTH};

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

/// Draws the library card-size slider without a filled progress track.
///
/// The slider snaps to 32-pixel levels; the thumb is drawn separately so the
/// track stays neutral. Returns whether the user changed the value.
pub(crate) fn card_size_slider(ui: &mut Ui<'_>, value: &mut u16, disabled: bool) -> bool {
    const WIDTH: f32 = 180.0;
    const THUMB: f32 = 16.0;
    *value = (*value).clamp(MIN_CARD_WIDTH, MAX_CARD_WIDTH);
    let theme = ui.theme();
    let mut slider_theme = theme;
    slider_theme.accent = theme.accent.alpha(0.0);
    let mut changed = false;
    ui.stack().w(WIDTH).h(THUMB).items_center().children(|ui| {
        changed = ui.with_theme(slider_theme, |ui| {
            ui.slider(value, MIN_CARD_WIDTH..=MAX_CARD_WIDTH)
                .step(32)
                .w(WIDTH)
                .disabled(disabled)
                .changed()
        });
        let fraction =
            f32::from(*value - MIN_CARD_WIDTH) / f32::from(MAX_CARD_WIDTH - MIN_CARD_WIDTH);
        let x = fraction * (WIDTH - THUMB);
        let color = if disabled {
            theme.border_strong
        } else {
            theme.accent
        };
        ui.container(
            Style::default()
                .w(THUMB)
                .h(THUMB)
                .rounded(THUMB / 2.0)
                .bg(color)
                .offset(x, 0.0),
        )
        .children(|_| {});
    });
    changed
}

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
