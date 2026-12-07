//! Shared layout grammar for the desktop.
//!
//! The values follow the reference study of winc's interface: one compact top
//! bar, a single navigation row, grouped cards, a quiet status bar, and a small
//! set of gaps. Sizes are logical pixels; text and control heights still come
//! from CPUI's theme so system text scaling keeps working.

use cpui::{CursorIcon, IconName, Style, Ui};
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

/// Draws one sidebar navigation row and reports whether it was clicked.
pub(crate) fn nav_item(ui: &mut Ui<'_>, icon: IconName, label: &str, selected: bool) -> bool {
    let theme = ui.theme();
    let background = if selected {
        theme.secondary
    } else {
        theme.background.alpha(0.0)
    };
    let style = Style::row()
        .w_fill()
        .h(34)
        .items_center()
        .gap(10)
        .px(10)
        .rounded(theme.radius)
        .bg(background);
    let (_, response) = ui
        .container(style)
        .hover(|style| {
            style.bg(if selected {
                theme.secondary
            } else {
                theme.muted
            })
        })
        .children_with_response(|ui| {
            ui.icon(icon).text_color(if selected {
                theme.foreground
            } else {
                theme.muted_foreground
            });
            ui.text(label);
        });
    if response.hovered() {
        ui.set_cursor(CursorIcon::Pointer);
    }
    response.clicked()
}

/// Draws a `Parent > Current` breadcrumb with a one-line description.
pub(crate) fn breadcrumb(ui: &mut Ui<'_>, parent: &str, current: &str, description: &str) {
    let theme = ui.theme();
    ui.column().w_fill().gap(2).children(|ui| {
        ui.row().items_center().gap(6).children(|ui| {
            ui.text(parent).text_sm().muted();
            ui.icon(IconName::ChevronRight)
                .size(theme.font_size_sm)
                .text_color(theme.muted_foreground);
            ui.text(current).font_semibold();
        });
        if !description.is_empty() {
            ui.text(description).text_sm().muted();
        }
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
        .min_h(54)
        .items_center()
        .gap(ROW_GAP)
        .children(|ui| {
            ui.column().gap(2).w_fill().self_center().children(|ui| {
                ui.text(title);
                if let Some(description) = description {
                    ui.text(description).text_sm().muted();
                }
            });
            ui.row()
                .w_fill()
                .min_h(32)
                .items_center()
                .justify_end()
                .children(control);
        });
}
