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
            .button(cpui::t!("window-minimize"))
            .icon(IconName::Minus)
            .ghost()
            .small()
            .icon_only()
            .tooltip(cpui::t!("window-minimize"))
            .clicked()
        {
            minimize = true;
        }
        let toggle = if maximized {
            "window-restore"
        } else {
            "window-maximize"
        };
        if ui
            .button(cpui::t!(toggle))
            .icon(if maximized {
                IconName::WindowRestore
            } else {
                IconName::WindowMaximize
            })
            .ghost()
            .small()
            .icon_only()
            .tooltip(cpui::t!(toggle))
            .clicked()
        {
            toggle_maximize = true;
        }
        if ui
            .button(cpui::t!("window-close"))
            .icon(IconName::Close)
            .ghost()
            .small()
            .icon_only()
            .tooltip(cpui::t!("window-close"))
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
