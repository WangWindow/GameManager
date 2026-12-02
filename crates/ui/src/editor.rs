//! Game editor: identity, runner, launch configuration, profile, danger.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::button::{Button, ButtonVariants as _};
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _, StyledExt as _,
};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, Styled as _, px,
};
use std::path::PathBuf;

use gamemanager_api::RunnerKind;
use gamemanager_ui_components::form_controls::{TextArea, TextInput};
use gamemanager_ui_components::navigation::{DropdownMenu as _, PopupMenuItem};
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, Card, PathField, SectionHeader, Tone, hint, info_callout,
};

use super::controls::{runner_icon, wine_prefix_name, wine_prefix_ready};
use super::forms::{EditorRecovery, EntryPick};
use super::shell::Desktop;

pub(super) fn editor_content(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    cx: &gpui::App,
) -> AnyElement {
    let Some(form) = &app.editor else {
        return gpui::div().into_any_element();
    };
    let busy = app.busy();
    let selected_prefix = form.wine_prefix.clone();
    let prefix_ready = wine_prefix_ready(app, selected_prefix.as_deref());
    let entry_value = form.entry.read(cx).value().to_string();
    let cover_value = form.cover.read(cx).value().to_string();
    let root_value = form.root.read(cx).value().to_string();
    let command_value = form.command.read(cx).value().to_string();

    let mut body = gpui::div().v_flex().w_full().gap(px(14.0));

    if let Some(recovery) = &form.recovery {
        body = body.child(recovery_callout(theme, recovery));
    }

    body = body.child(section(
        "Identity",
        if form.recovery.is_some() {
            "Choose the moved entry. Other settings are kept."
        } else {
            "What appears in the library and how it starts."
        },
        gpui::div()
            .v_flex()
            .w_full()
            .gap(px(12.0))
            .child(field(
                theme,
                "Title",
                None,
                TextInput::new(&form.title)
                    .aria_label("Title")
                    .disabled(busy),
                None,
            ))
            .child(
                gpui::div()
                    .v_flex()
                    .w_full()
                    .gap(px(4.0))
                    .child(path_field_form(
                        view,
                        theme,
                        "Entry",
                        &form.entry,
                        &entry_value,
                        busy,
                        false,
                        BrowseKind::Entry,
                    ))
                    .child(hint(theme, "Files and folders are detected automatically.")),
            )
            .child(path_field_form(
                view,
                theme,
                "Cover",
                &form.cover,
                &cover_value,
                busy,
                true,
                BrowseKind::Cover,
            )),
    ));

    let mut runner_row = gpui::div().h_flex().flex_wrap().gap(px(3.0));
    for (index, kind) in RunnerKind::ALL.into_iter().enumerate() {
        let entity = view.clone();
        let selected = form.explicit_runner && form.runner == kind;
        runner_row = runner_row.child(
            Button::new(("editor-runner", index))
                .icon(Icon::new(runner_icon(kind)).size(px(15.0)))
                .label(kind.label())
                .small()
                .selected(selected)
                .when(selected, |button| button.secondary())
                .when(!selected, |button| button.outline())
                .disabled(busy)
                .tooltip(format!("Use the {} runner", kind.label()))
                .on_click(move |_, _, cx| {
                    entity.update(cx, |this, cx| this.set_runner(kind, cx));
                }),
        );
    }
    let runner_note = if form.explicit_runner {
        match form.runner {
            RunnerKind::Native => "Executable or script on this machine.",
            RunnerKind::Nwjs => "Folder, manifest, or HTML document.",
            RunnerKind::Umu => "Windows executable through a Wine prefix managed by UMU.",
            RunnerKind::External => "Any input file plus a custom command.",
        }
    } else {
        "Detected from the entry. Choose a runner to override it."
    };
    let mut runner_body = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(10.0))
        .child(runner_row)
        .child(hint(theme, runner_note));
    if form.runner == RunnerKind::External {
        runner_body = runner_body
            .child(path_field_form(
                view,
                theme,
                "Command",
                &form.command,
                &command_value,
                busy,
                false,
                BrowseKind::Command,
            ))
            .child(hint(theme, "Bare names resolve through PATH."));
    }
    if form.explicit_runner && form.runner == RunnerKind::Umu {
        runner_body = runner_body.child(wine_prefix_picker(
            app,
            view,
            theme,
            form,
            busy,
            prefix_ready,
        ));
    }
    body = body.child(section(
        "Runner",
        "Choose how GameManager starts this game.",
        runner_body,
    ));

    body = body.child(section(
        "Launch",
        "Working directory and literal arguments.",
        gpui::div()
            .v_flex()
            .w_full()
            .gap(px(12.0))
            .child(path_field_form(
                view,
                theme,
                "Working directory",
                &form.root,
                &root_value,
                busy,
                true,
                BrowseKind::Root,
            ))
            .child(hint(theme, "Blank uses the entry’s directory."))
            .child(field(
                theme,
                "Arguments",
                Some("one per line"),
                TextArea::new(&form.arguments)
                    .aria_label("Arguments")
                    .disabled(busy),
                Some("${game_path} and ${game_name} expand without a shell."),
            )),
    ));

    if let (Some(profile), Some(state)) = (&form.profile, &form.profile_field) {
        body = body.child(section(
            "Profile",
            "Game data stays with this library entry.",
            gpui::div()
                .v_flex()
                .w_full()
                .gap(px(8.0))
                .child(field_label(
                    theme,
                    "Data directory",
                    false,
                    PathField::new(state)
                        .aria_label("Profile data directory")
                        .reveal(profile)
                        .disabled(busy),
                ))
                .child(hint(
                    theme,
                    "Removing this game does not delete these files.",
                )),
        ));
    }

    if let Some(id) = form.id {
        let remove = view.clone();
        body = body.child(
            Card::new()
                .border_color(theme.color.danger.hsla())
                .child(
                    gpui::div()
                        .h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            Icon::new(IconName::CircleAlert)
                                .size(px(18.0))
                                .text_color(theme.color.danger.hsla()),
                        )
                        .child(
                            gpui::div()
                                .v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.0))
                                .child(
                                    gpui::div()
                                        .text_size(px(theme.text.body))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme.color.text.hsla())
                                        .child("Remove from library"),
                                )
                                .child(hint(
                                    theme,
                                    "Only the library record is removed. Files, profiles, and saves stay.",
                                )),
                        )
                        .child(
                            AppButton::new("remove-game")
                                .label("Remove")
                                .danger()
                                .outline()
                                .small()
                                .disabled(busy)
                                .on_click(move |_, window, cx| {
                                    remove.update(cx, |this, cx| this.remove(id, window, cx));
                                }),
                        ),
                ),
        );
    }

    body.into_any_element()
}

fn section(title: &str, description: &str, body: impl IntoElement) -> AnyElement {
    Card::new()
        .child(SectionHeader::new(title).description(description))
        .child(body)
        .into_any_element()
}

/// Keeps a moved entry visible while the rest of the game record is preserved.
fn recovery_callout(theme: &UiTheme, recovery: &EditorRecovery) -> AnyElement {
    Card::new()
        .border_color(theme.color.warning.hsla())
        .child(
            gpui::div()
                .v_flex()
                .w_full()
                .gap(px(7.0))
                .child(
                    gpui::div()
                        .h_flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Icon::new(IconName::TriangleAlert)
                                .size(px(17.0))
                                .text_color(theme.color.warning.hsla()),
                        )
                        .child(
                            gpui::div()
                                .text_size(px(theme.text.body))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.color.text.hsla())
                                .child("Find the game entry"),
                        ),
                )
                .child(info_callout(
                    theme,
                    Tone::Warning,
                    format!(
                        "The recorded entry no longer exists: {}",
                        recovery.missing_entry.display()
                    ),
                ))
                .child(hint(
                    theme,
                    "Choose the moved file or folder in Entry below. The runner, arguments, and other settings are kept. If the working directory also moved, clear it to use the new entry’s folder.",
                )),
        )
        .into_any_element()
}

#[derive(Clone, Copy)]
enum BrowseKind {
    Entry,
    Cover,
    Root,
    Command,
}

#[allow(clippy::too_many_arguments)]
fn path_field_form(
    view: &Entity<Desktop>,
    theme: &UiTheme,
    label: &str,
    state: &Entity<gamemanager_ui_kit::backend::component::input::InputState>,
    value: &str,
    busy: bool,
    optional: bool,
    browse: BrowseKind,
) -> AnyElement {
    let mut field = PathField::new(state)
        .aria_label(label)
        .editable()
        .disabled(busy);
    if !value.trim().is_empty() {
        field = match browse {
            BrowseKind::Root => field.reveal(PathBuf::from(value)),
            BrowseKind::Entry | BrowseKind::Cover | BrowseKind::Command => {
                field.reveal_file(PathBuf::from(value))
            }
        };
    }
    let entity = view.clone();
    let field = if matches!(browse, BrowseKind::Entry) {
        let folder = view.clone();
        field
            .browse_action(
                IconName::FileSearch,
                "Choose game file",
                move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.browse_entry(EntryPick::File, window, cx)
                    });
                },
            )
            .browse_action(
                IconName::FolderSearch,
                "Choose game folder",
                move |_, window, cx| {
                    folder.update(cx, |this, cx| {
                        this.browse_entry(EntryPick::Folder, window, cx);
                    });
                },
            )
    } else {
        field.on_browse(move |_, window, cx| {
            entity.update(cx, |this, cx| match browse {
                BrowseKind::Cover => this.browse_cover(window, cx),
                BrowseKind::Root => this.browse_root(window, cx),
                BrowseKind::Command => this.browse_command(window, cx),
                BrowseKind::Entry => unreachable!("entry pickers use separate modes"),
            });
        })
    };
    field_label(theme, label, optional, field)
}

fn wine_prefix_picker(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    form: &super::forms::EditorForm,
    busy: bool,
    ready: bool,
) -> AnyElement {
    let selected = form.wine_prefix.clone();
    let label = wine_prefix_name(selected.as_deref());
    let prefixes: Vec<(String, bool)> = app
        .wine_list
        .iter()
        .map(|prefix| (prefix.id.clone(), prefix.ready))
        .collect();
    let picker_entity = view.clone();
    let picker = Button::new("wine-prefix-picker")
        .label(label.clone())
        .icon(Icon::new(IconName::Wine).size(px(15.0)))
        .dropdown_caret(true)
        .outline()
        .small()
        .tooltip("Choose a Wine prefix")
        .accessibility_label(format!("Wine prefix: {label}"))
        .disabled(busy)
        .dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            {
                let entity = picker_entity.clone();
                menu = menu.item(
                    PopupMenuItem::new("Default")
                        .checked(selected.is_none())
                        .on_click(move |_, _, cx| {
                            entity.update(cx, |this, cx| this.set_wine_prefix(None, cx));
                        }),
                );
            }
            for (id, ready) in &prefixes {
                let entity = picker_entity.clone();
                let id = id.clone();
                let ready = *ready;
                menu = menu.item(
                    PopupMenuItem::new(if ready {
                        id.clone()
                    } else {
                        format!("{id} · Not ready")
                    })
                    .checked(selected.as_deref() == Some(id.as_str()))
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |this, cx| this.set_wine_prefix(Some(id.clone()), cx));
                    }),
                );
            }
            menu
        });

    let mut body = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(7.0))
        .child(field_label(theme, "Wine prefix", false, picker));
    if !ready {
        body = body.child(info_callout(
            theme,
            Tone::Warning,
            "This Wine prefix isn’t ready. Launch stays disabled until it is prepared in Settings › Components.",
        ));
    }
    body.into_any_element()
}

fn field(
    theme: &UiTheme,
    label: &str,
    optional: Option<&str>,
    control: impl IntoElement,
    hint_text: Option<&str>,
) -> AnyElement {
    let mut content = field_label(theme, label, optional.is_some(), control);
    if let Some(hint_text) = hint_text {
        content = gpui::div()
            .v_flex()
            .w_full()
            .gap(px(4.0))
            .child(content)
            .child(hint(theme, hint_text))
            .into_any_element();
    }
    content
}

fn field_label(
    theme: &UiTheme,
    label: &str,
    optional: bool,
    control: impl IntoElement,
) -> AnyElement {
    let mut label_row = gpui::div().h_flex().items_center().gap(px(7.0)).child(
        gpui::div()
            .text_size(px(theme.text.caption))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.color.text_secondary.hsla())
            .child(label.to_owned()),
    );
    if optional {
        label_row = label_row.child(
            gpui::div()
                .text_size(px(theme.text.caption))
                .text_color(theme.color.text_tertiary.hsla())
                .child("Optional"),
        );
    }
    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(5.0))
        .child(label_row)
        .child(control)
        .into_any_element()
}
