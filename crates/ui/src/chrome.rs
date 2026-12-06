//! Window controls shown inside the top bar when the application draws its own
//! title bar.

use cpui::{IconName, Ui};

/// Draws minimize, maximize/restore, and close at the end of the top bar.
///
/// The caller decides whether the window has system decorations; with them this
/// is not drawn at all.
pub(crate) fn window_controls(ui: &mut Ui<'_>) {
    let maximized = ui.window_maximized();
    let mut minimize = false;
    let mut toggle_maximize = false;
    let mut close = false;

    ui.row().items_center().gap(2).children(|ui| {
        if ui
            .button("Minimize")
            .icon(IconName::Minus)
            .ghost()
            .small()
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
            .small()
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
            .small()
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
