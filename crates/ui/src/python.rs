//! Settings · Python: the managed CPython that UMU uses.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, px,
};

use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{AppButton, Card, Tone, badge, hint, icon_tile, info_callout};

use super::controls::path_field;
use super::paths::{PYTHON_BIN, PYTHON_DIR};
use super::progress::progress_lane;
use super::shell::Desktop;

pub(super) fn python_content(app: &Desktop, view: &Entity<Desktop>, theme: &UiTheme) -> AnyElement {
    let busy = app.busy();
    let python = &app.python;
    let ready = python.ready;
    let version = if python.version.is_empty() {
        "Unknown version".to_owned()
    } else {
        format!("Python {}", python.version)
    };
    let install = view.clone();
    let install_button = AppButton::new("python-install")
        .label("Install Python")
        .icon(IconName::Download)
        .primary()
        .disabled(busy)
        .on_click(move |_, window, cx| {
            install.update(cx, |this, cx| this.install_python(window, cx));
        });

    let python_progress = app.progress_for_python();
    let show_install = !ready || python_progress.is_some();
    let mut install_area = gpui::div().h_flex().items_center().gap(px(8.0));
    install_area = install_area.child(progress_lane("python-progress", python_progress, theme));
    if !ready {
        install_area = install_area.child(install_button);
    }

    let mut body = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(theme.space.sm))
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_start()
                .gap(px(theme.space.sm))
                .child(icon_tile(theme, IconName::Terminal, Tone::Accent, 42.0))
                .child(
                    gpui::div()
                        .v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.0))
                        .child(
                            gpui::div()
                                .h_flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    gpui::div()
                                        .text_size(px(theme.text.subtitle))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.color.text.hsla())
                                        .child("Managed Python"),
                                )
                                .child(if ready {
                                    badge(theme, Tone::Success, "Ready")
                                } else {
                                    badge(theme, Tone::Warning, "Not installed")
                                }),
                        )
                        .child(
                            gpui::div()
                                .text_size(px(theme.text.body))
                                .text_color(theme.color.text_secondary.hsla())
                                .child(version),
                        )
                        .child(hint(
                            theme,
                            "Pinned CPython used by UMU. Installed with uv; the uv installer is not kept after setup.",
                        )),
                )
                .when(show_install, |this| this.child(install_area)),
        );
    if let Some(state) = app.paths.get(PYTHON_DIR) {
        body = body.child(path_field(
            theme,
            &state,
            "Python runtime",
            &python.directory,
            gamemanager_ui_components::RevealKind::Directory,
        ));
    }
    if let Some(state) = app.paths.get(PYTHON_BIN) {
        body = body.child(path_field(
            theme,
            &state,
            "Interpreter",
            &python.interpreter,
            gamemanager_ui_components::RevealKind::File,
        ));
    }
    if !python.uv_version.is_empty() {
        body = body.child(hint(
            theme,
            format!("Install definition: uv {}", python.uv_version),
        ));
    }
    if !ready {
        body = body.child(info_callout(
            theme,
            Tone::Info,
            "UMU installs this automatically when needed. You can install it now.",
        ));
    }

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(theme.space.md))
        .child(Card::new().child(body))
        .into_any_element()
}
