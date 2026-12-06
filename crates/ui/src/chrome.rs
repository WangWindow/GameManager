//! Application-drawn window title bar shown instead of system decorations.

use cpui::{IconName, Ui};

use crate::app::GameManager;

const TITLE_BAR_HEIGHT: f32 = 38.0;

/// Draws the title bar and its window controls when the preference selected
/// the application-drawn chrome.
pub(crate) fn title_bar(app: &GameManager, ui: &mut Ui<'_>) {
    if !app.custom_title_bar {
        return;
    }
    let theme = ui.theme();
    let maximized = ui.window_maximized();
    let mut minimize = false;
    let mut toggle_maximize = false;
    let mut close = false;

    ui.row()
        .w_fill()
        .h(TITLE_BAR_HEIGHT)
        .items_center()
        .gap(6)
        .pl(12)
        .pr(6)
        .bg(theme.muted)
        .drag_window()
        .children(|ui| {
            ui.icon(IconName::Play)
                .size(theme.font_size + 2.0)
                .text_color(theme.accent);
            ui.text("GameManager").text_sm().font_semibold().w_fill();
            if ui
                .button("Minimize")
                .icon(IconName::Minus)
                .ghost()
                .icon_only()
                .tooltip("Minimize")
                .clicked()
            {
                minimize = true;
            }
            if ui
                .button(if maximized { "Restore" } else { "Maximize" })
                .icon(if maximized {
                    IconName::WindowRestore
                } else {
                    IconName::WindowMaximize
                })
                .ghost()
                .icon_only()
                .tooltip(if maximized { "Restore" } else { "Maximize" })
                .clicked()
            {
                toggle_maximize = true;
            }
            if ui
                .button("Close")
                .icon(IconName::Close)
                .ghost()
                .icon_only()
                .tooltip("Close")
                .clicked()
            {
                close = true;
            }
        });

    if minimize {
        ui.minimize_window();
    }
    if toggle_maximize {
        ui.set_window_maximized(!maximized);
    }
    if close {
        ui.close_window();
    }
}
