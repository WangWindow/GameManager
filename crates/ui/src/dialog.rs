//! One dialog host renders the active draft and its footer actions.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::{
    Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window,
};

use gamemanager_ui_components::composition::scroll_area;
use gamemanager_ui_components::overlays::WindowExt as _;
use gamemanager_ui_components::theme::{ColorExt, active};
use gamemanager_ui_components::{AppButton, Tone, info_callout};

use super::editor::editor_content;
use super::scan::scan_content;
use super::settings::settings_content;
use super::shell::{Desktop, DialogKind, operation_bar};

/// Observes the controller so an open dialog follows asynchronous results.
pub(super) struct DialogBody {
    app: Entity<Desktop>,
    _subscription: Subscription,
}

impl DialogBody {
    pub(super) fn new(app: Entity<Desktop>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        Self {
            app,
            _subscription: subscription,
        }
    }
}

impl Render for DialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *active(cx);
        let app_cx: &gpui::App = cx;
        let (dialog, error, busy_label, progress, save_label, import_count, body) = {
            let app = self.app.read(cx);
            let body = match app.dialog {
                Some(DialogKind::Game) => editor_content(app, &self.app, &theme, app_cx),
                Some(DialogKind::Scan) => scan_content(app, &self.app, &theme),
                Some(DialogKind::Settings) => settings_content(app, &self.app, &theme, window),
                None => gpui::div().into_any_element(),
            };
            let save_label = if app.editor.as_ref().is_some_and(|form| form.id.is_some()) {
                "Save"
            } else {
                "Add"
            };
            let import_count = app
                .scan
                .as_ref()
                .map(|scan| {
                    scan.candidates
                        .iter()
                        .enumerate()
                        .filter(|(index, candidate)| {
                            !candidate.duplicate
                                && scan.selected.get(*index).copied().unwrap_or(false)
                        })
                        .count()
                })
                .unwrap_or(0);
            (
                app.dialog,
                app.error.clone(),
                app.busy.clone(),
                app.progress.clone(),
                save_label,
                import_count,
                body,
            )
        };
        let busy = busy_label.is_some();
        let mut content = gpui::div().v_flex().w_full().gap(gpui::px(14.0));
        if let Some(error) = error {
            content = content.child(info_callout(&theme, Tone::Danger, error));
        }
        if let Some(progress) = progress {
            content = content.child(operation_bar(&progress, &theme));
        } else if let Some(label) = busy_label {
            content = content.child(
                gpui::div()
                    .h_flex()
                    .items_center()
                    .gap(gpui::px(7.0))
                    .text_size(gpui::px(theme.text.label))
                    .text_color(theme.color.text_secondary.hsla())
                    .child(label),
            );
        }
        if dialog == Some(DialogKind::Settings) {
            content = content.child(body);
        } else {
            content = content.child(
                scroll_area("dialog-scroll")
                    .max_h(gpui::px(
                        (window.viewport_size().height.as_f32() - 230.0).max(180.0),
                    ))
                    .child(body),
            );
        }
        let mut footer = gpui::div()
            .h_flex()
            .w_full()
            .justify_end()
            .gap(gpui::px(8.0))
            .pt(gpui::px(4.0));
        match dialog {
            Some(DialogKind::Game) => {
                let save = self.app.clone();
                footer = footer
                    .child(
                        AppButton::new("dialog-cancel")
                            .label("Cancel")
                            .ghost()
                            .disabled(busy)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        AppButton::new("dialog-save")
                            .label(save_label)
                            .primary()
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                save.update(cx, |this, cx| this.save_editor(window, cx));
                            }),
                    );
            }
            Some(DialogKind::Scan) => {
                let import = self.app.clone();
                footer = footer
                    .child(
                        AppButton::new("dialog-cancel")
                            .label("Cancel")
                            .ghost()
                            .disabled(busy)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        AppButton::new("dialog-import")
                            .label(format!("Import {import_count}"))
                            .primary()
                            .disabled(busy || import_count == 0)
                            .on_click(move |_, window, cx| {
                                import.update(cx, |this, cx| this.import_scan(window, cx));
                            }),
                    );
            }
            Some(DialogKind::Settings) | None => {
                footer = footer.child(
                    AppButton::new("dialog-close")
                        .label("Close")
                        .outline()
                        .disabled(busy)
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                );
            }
        }
        content.child(footer)
    }
}
