//! Page and section headers that keep hierarchy calm and consistent.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::{
    AnyElement, FontWeight, IntoElement, ParentElement, Styled as _, Window, px,
};

use crate::theme::{ColorExt, active};

use crate::surface::{Tone, icon_tile};

/// A page title, optional leading icon, supporting sentence, and trailing actions.
#[derive(Default, IntoElement)]
pub struct PageHeader {
    icon: Option<(IconName, Tone)>,
    title: gpui::SharedString,
    description: Option<gpui::SharedString>,
    actions: Vec<AnyElement>,
}

impl PageHeader {
    #[must_use]
    pub fn new(title: impl Into<gpui::SharedString>) -> Self {
        Self {
            icon: None,
            title: title.into(),
            description: None,
            actions: Vec::new(),
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName, tone: Tone) -> Self {
        self.icon = Some((icon, tone));
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<gpui::SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    #[must_use]
    pub fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }
}

impl gpui::RenderOnce for PageHeader {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = active(cx);
        let mut heading = gpui::div().h_flex().items_center().gap(px(theme.space.sm));
        if let Some((icon, tone)) = self.icon {
            heading = heading.child(icon_tile(theme, icon, tone, 44.0));
        }
        let mut text = gpui::div().v_flex().min_w_0().gap(px(3.0)).child(
            gpui::div()
                .text_size(px(theme.text.display))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.color.text.hsla())
                .child(self.title),
        );
        if let Some(description) = self.description {
            text = text.child(
                gpui::div()
                    .text_size(px(theme.text.label))
                    .line_height(px(18.0))
                    .text_color(theme.color.text_secondary.hsla())
                    .child(description),
            );
        }
        heading = heading.child(text);
        gpui::div()
            .h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(theme.space.md))
            .child(heading)
            .child(
                gpui::div()
                    .h_flex()
                    .items_center()
                    .gap(px(theme.space.xs))
                    .children(self.actions),
            )
    }
}

/// A section heading inside a page, above its card or list.
#[derive(Default, IntoElement)]
pub struct SectionHeader {
    title: gpui::SharedString,
    description: Option<gpui::SharedString>,
    action: Option<AnyElement>,
}

impl SectionHeader {
    #[must_use]
    pub fn new(title: impl Into<gpui::SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            action: None,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<gpui::SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl gpui::RenderOnce for SectionHeader {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = active(cx);
        let mut text = gpui::div().v_flex().min_w_0().gap(px(2.0)).child(
            gpui::div()
                .text_size(px(theme.text.subtitle))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.color.text.hsla())
                .child(self.title),
        );
        if let Some(description) = self.description {
            text = text.child(
                gpui::div()
                    .text_size(px(theme.text.label))
                    .text_color(theme.color.text_secondary.hsla())
                    .child(description),
            );
        }
        gpui::div()
            .h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(theme.space.sm))
            .child(text)
            .children(self.action)
    }
}

/// A compact segmented toolbar container.
#[derive(Default, IntoElement)]
pub struct ToolbarGroup {
    children: Vec<AnyElement>,
}

impl ToolbarGroup {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for ToolbarGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl gpui::RenderOnce for ToolbarGroup {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = active(cx);
        gpui::div()
            .h_flex()
            .items_center()
            .gap(px(2.0))
            .p(px(2.0))
            .rounded(px(theme.radius.control))
            .border_1()
            .border_color(theme.color.border.hsla())
            .bg(theme.color.surface_alt.hsla())
            .children(self.children)
    }
}
