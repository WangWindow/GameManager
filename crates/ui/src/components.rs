//! Settings · Components: shared runtimes, with Wine prefixes nested under UMU.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::button::{Button, ButtonVariants as _};
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Sizable as _, StyledExt as _,
};
use gamemanager_ui_kit::backend::{
    AnyElement, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, px,
};

use gamemanager_api::{Component, ComponentAction, ComponentSummary};
use gamemanager_ui_components::form_controls::TextInput;
use gamemanager_ui_components::navigation::{DropdownMenu as _, PopupMenuItem};
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{
    AppButton, Card, PathField, SectionHeader, Tone, badge, divider, hint, icon_tile, info_callout,
};

use super::controls::path_field;
use super::paths::{self, WINE_DEFAULT};
use super::progress::progress_lane;
use super::shell::Desktop;

pub(super) fn components_content(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
) -> AnyElement {
    let mut page = gpui::div().v_flex().w_full().gap(px(theme.space.md));
    for component in Component::ALL {
        let status = app
            .components
            .iter()
            .find(|status| status.component == component);
        page = page.child(component_card(component, status, app, view, theme));
    }
    page.into_any_element()
}

fn component_card(
    component: Component,
    status: Option<&ComponentSummary>,
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
) -> AnyElement {
    let busy = app.busy();
    let version = status.and_then(|status| status.version.clone());
    let error = status.and_then(|status| status.error.clone());
    let directory = status
        .map(|status| status.directory.clone())
        .unwrap_or_else(|| component.directory(&app.data_root));
    let (description, icon) = match component {
        Component::Nwjs => (
            "Chromium and Node runtime for NW.js games.",
            IconName::AppWindow,
        ),
        Component::Umu => (
            "Windows games through Proton and the Steam Runtime.",
            IconName::Component,
        ),
    };

    let mut actions = gpui::div().h_flex().items_center().gap(px(4.0));
    actions = actions.child(progress_lane(
        format!("component-progress-{}", component.key()),
        app.progress_for_component(component),
        theme,
    ));
    if version.is_some() {
        let entity = view.clone();
        actions = actions.child(
            AppButton::new(format!("component-update-{}", component.key()))
                .label(if component == Component::Nwjs {
                    "Update"
                } else {
                    "Repair"
                })
                .icon(if component == Component::Nwjs {
                    IconName::Download
                } else {
                    IconName::RefreshCw
                })
                .outline()
                .small()
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.component_action(component, ComponentAction::Update, window, cx)
                    });
                }),
        );
        let entity = view.clone();
        actions = actions.child(
            AppButton::new(format!("component-remove-{}", component.key()))
                .icon(IconName::Trash)
                .small()
                .tooltip(format!("Remove {}", component.label()))
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.component_action(component, ComponentAction::Remove, window, cx)
                    });
                }),
        );
    } else {
        let entity = view.clone();
        actions = actions.child(
            AppButton::new(format!("component-install-{}", component.key()))
                .label("Install")
                .icon(IconName::Download)
                .primary()
                .small()
                .disabled(busy || error.is_some())
                .on_click(move |_, window, cx| {
                    entity.update(cx, |this, cx| {
                        this.component_action(component, ComponentAction::Install, window, cx)
                    });
                }),
        );
    }

    let version_badge = match &version {
        Some(version) => badge(theme, Tone::Success, format!("Installed · {version}")),
        None => badge(theme, Tone::Neutral, "Not installed"),
    };

    let mut body = gpui::div().v_flex().w_full().gap(px(theme.space.sm)).child(
        gpui::div()
            .h_flex()
            .w_full()
            .items_start()
            .gap(px(theme.space.sm))
            .child(icon_tile(theme, icon, Tone::Accent, 42.0))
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
                                    .child(component.label()),
                            )
                            .child(version_badge),
                    )
                    .child(hint(theme, description)),
            )
            .child(actions),
    );
    if let Some(state) = app.paths.get(&paths::component(component.key())) {
        body = body.child(path_field(
            theme,
            &state,
            "Install location",
            &directory,
            gamemanager_ui_components::RevealKind::Directory,
        ));
    }
    if let Some(error) = error {
        body = body.child(info_callout(theme, Tone::Danger, error));
    }

    if component == Component::Umu {
        let umu_installed = version.is_some();
        body = body
            .child(divider(theme))
            .child(wine_prefixes(app, view, theme, umu_installed));
    }

    Card::new().child(body).into_any_element()
}

fn wine_prefixes(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    umu_installed: bool,
) -> AnyElement {
    let busy = app.busy();
    let prefix_count = app.wine_list.len();
    let mut rows = gpui::div().v_flex().w_full().gap(px(theme.space.xs));

    rows = rows.child(wine_prefix_row(
        app,
        view,
        theme,
        None,
        &app.wine.directory,
        app.wine.ready,
        WINE_DEFAULT,
        true,
        umu_installed,
    ));
    for prefix in &app.wine_list {
        rows = rows.child(wine_prefix_row(
            app,
            view,
            theme,
            Some(prefix.id.clone()),
            &prefix.directory,
            prefix.ready,
            &paths::wine_prefix(&prefix.id),
            true,
            umu_installed,
        ));
    }

    let create_entity = view.clone();
    let create = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(5.0))
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(6.0))
                .child(
                    gpui::div().flex_1().min_w_0().child(
                        TextInput::new(&app.new_prefix)
                            .disabled(busy)
                            .aria_label("New Wine prefix name"),
                    ),
                )
                .child(
                    AppButton::new("wine-prefix-create")
                        .label("Create")
                        .icon(IconName::Plus)
                        .outline()
                        .small()
                        .disabled(busy || !umu_installed)
                        .on_click(move |_, window, cx| {
                            create_entity.update(cx, |this, cx| {
                                this.create_wine_prefix(window, cx);
                            });
                        }),
                ),
        )
        .child(hint(
            theme,
            "Lowercase letters, digits, or hyphens; “default” is reserved.",
        ));
    let mut create = create;
    if let Some(error) = &app.new_prefix_error {
        create = create.child(
            gpui::div()
                .text_size(px(theme.text.caption))
                .text_color(theme.color.danger.hsla())
                .child(error.clone()),
        );
    }

    gpui::div()
        .v_flex()
        .w_full()
        .gap(px(theme.space.sm))
        .child(
            SectionHeader::new("Wine prefixes")
                .description("Each prefix has its own Windows filesystem.")
                .action(badge(theme, Tone::Neutral, format!("{prefix_count} named"))),
        )
        .child(rows)
        .child(create)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn wine_prefix_row(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    id: Option<String>,
    directory: &std::path::Path,
    ready: bool,
    path_key: &str,
    show_wine_icon: bool,
    umu_installed: bool,
) -> AnyElement {
    let busy = app.busy();
    let label = match &id {
        Some(id) => id.clone(),
        None => "Default".into(),
    };
    let tools_disabled = busy || !ready || !umu_installed;
    let prepare_entity = view.clone();
    let tools_entity = view.clone();
    let prepare_id = id.clone();
    let tools_id = id.clone();
    let path_state = app.paths.get(path_key);

    let mut header = gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(theme.space.xs));
    if show_wine_icon {
        header = header.child(
            Icon::new(IconName::Wine)
                .size(px(15.0))
                .text_color(theme.color.text_tertiary.hsla()),
        );
    }
    header = header
        .child(
            gpui::div()
                .text_size(px(theme.text.body))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.color.text.hsla())
                .child(label.clone()),
        )
        .child(if ready {
            badge(theme, Tone::Success, "Ready")
        } else {
            badge(theme, Tone::Warning, "Not ready")
        })
        .child(gpui::div().flex_1())
        .child(
            AppButton::new(SharedString::from(format!("wine-prefix-prepare-{label}")))
                .icon(if ready {
                    IconName::RefreshCw
                } else {
                    IconName::Download
                })
                .small()
                .tooltip(if !umu_installed {
                    "Install UMU first"
                } else if ready {
                    "Repair this Wine prefix"
                } else {
                    "Create this Wine prefix"
                })
                .disabled(busy || !umu_installed)
                .on_click(move |_, window, cx| {
                    prepare_entity.update(cx, |this, cx| match prepare_id.clone() {
                        Some(id) => this.prepare_wine_prefix(id, window, cx),
                        None => this.prepare_wine(window, cx),
                    });
                }),
        )
        .child(wine_tools_button(tools_entity, tools_id, tools_disabled));

    let mut row = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(6.0))
        .p(px(theme.space.sm))
        .rounded(px(theme.radius.control))
        .border_1()
        .border_color(theme.color.border_subtle.hsla())
        .bg(theme.color.surface_alt.hsla())
        .child(header);
    if let Some(state) = path_state {
        row = row.child(
            PathField::new(&state)
                .aria_label(format!("Wine prefix {label} folder"))
                .reveal(directory),
        );
    }
    row.into_any_element()
}

fn wine_tools_button(view: Entity<Desktop>, id: Option<String>, disabled: bool) -> AnyElement {
    Button::new(SharedString::from(format!(
        "wine-tools-{}",
        id.as_deref().unwrap_or("default")
    )))
    .icon(Icon::new(IconName::Wrench).size(px(15.0)))
    .ghost()
    .small()
    .tooltip("Wine tools")
    .accessibility_label("Open Wine tools")
    .disabled(disabled)
    .dropdown_menu(move |menu, _, _| {
        let configuration = view.clone();
        let configuration_id = id.clone();
        let program = view.clone();
        let program_id = id.clone();
        menu.item(
            PopupMenuItem::new("Wine configuration")
                .icon(Icon::new(IconName::Settings2))
                .on_click(move |_, window, cx| {
                    configuration.update(cx, |this, cx| {
                        this.run_wine_tool(configuration_id.clone(), None, window, cx);
                    });
                }),
        )
        .item(
            PopupMenuItem::new("Run Windows program…")
                .icon(Icon::new(IconName::AppWindow))
                .on_click(move |_, window, cx| {
                    program.update(cx, |this, cx| {
                        this.choose_wine_program(program_id.clone(), window, cx);
                    });
                }),
        )
    })
    .into_any_element()
}
