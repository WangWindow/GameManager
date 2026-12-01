//! Composable layout and typography primitives.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::{
    AnyElement, App, ClipboardItem, Div, ElementId, FontWeight, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, px,
};

use crate::AppButton;
use crate::theme::{ColorExt as _, UiTheme, active};

pub use gamemanager_ui_kit::backend::base::{LayoutDirection, LogicalStyledExt};
pub use gamemanager_ui_kit::backend::component::button::ButtonGroup;
pub use gamemanager_ui_kit::backend::component::grid_layout::{GridLayout, grid_layout};
pub use gamemanager_ui_kit::backend::component::kbd::Kbd;
pub use gamemanager_ui_kit::backend::component::scroll::{
    Scrollable, ScrollableElement, Scrollbar, ScrollbarMode,
};
pub use gamemanager_ui_kit::backend::component::separator::Separator;
pub use gamemanager_ui_kit::backend::component::{
    ResizablePanel, ResizablePanelGroup, ResizableState, h_resizable, resizable_panel, v_resizable,
};

/// Themed text roles independent of layout and content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRole {
    Display,
    Title,
    Subtitle,
    Body,
    Caption,
    Monospace,
}

/// A styled text element; the returned `Div` can be customized normally.
#[must_use]
pub fn text(theme: &UiTheme, role: TextRole, content: impl Into<SharedString>) -> Div {
    let scale = theme.text;
    let (size, weight, color) = match role {
        TextRole::Display => (scale.display, FontWeight::SEMIBOLD, theme.color.text),
        TextRole::Title => (scale.title, FontWeight::SEMIBOLD, theme.color.text),
        TextRole::Subtitle => (scale.subtitle, FontWeight::SEMIBOLD, theme.color.text),
        TextRole::Body | TextRole::Monospace => (scale.body, FontWeight::NORMAL, theme.color.text),
        TextRole::Caption => (
            scale.caption,
            FontWeight::NORMAL,
            theme.color.text_secondary,
        ),
    };
    let element = gpui::div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color.hsla())
        .child(content.into());
    if role == TextRole::Monospace {
        element.font_family("monospace")
    } else {
        element
    }
}

/// A content box that tracks its width at a fixed width-to-height ratio.
#[must_use]
pub fn aspect_ratio(ratio: f32) -> Div {
    let ratio = if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    };
    gpui::div().w_full().aspect_ratio(ratio).overflow_hidden()
}

/// A vertical scrolling body; constrain its height with the returned builder.
#[must_use]
pub fn scroll_area(id: impl Into<ElementId>) -> Scrollable<Div> {
    gpui::div()
        .min_h_0()
        .min_w_0()
        .overflow_y_scrollbar()
        .id(id)
}

/// A labeled monospace code block with scrolling and an optional copy action.
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    title: SharedString,
    source: SharedString,
    copyable: bool,
    max_height: gpui::Pixels,
    background: Option<gpui::Hsla>,
}

impl CodeBlock {
    #[must_use]
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            source: source.into(),
            copyable: true,
            max_height: px(280.0),
            background: None,
        }
    }

    #[must_use]
    pub fn copyable(mut self, copyable: bool) -> Self {
        self.copyable = copyable;
        self
    }

    #[must_use]
    pub fn max_height(mut self, height: impl Into<gpui::Pixels>) -> Self {
        self.max_height = height.into();
        self
    }

    #[must_use]
    pub fn background(mut self, color: impl Into<gpui::Hsla>) -> Self {
        self.background = Some(color.into());
        self
    }
}

impl RenderOnce for CodeBlock {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = active(cx);
        let mut header = gpui::div()
            .h_flex()
            .justify_between()
            .items_center()
            .child(text(theme, TextRole::Caption, self.title));
        if self.copyable {
            let copied = self.source.clone();
            header = header.child(
                AppButton::new((self.id.clone(), "copy-code"))
                    .icon(IconName::Copy)
                    .tooltip("Copy code")
                    .small()
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.to_string()));
                    }),
            );
        }
        gpui::div()
            .v_flex()
            .rounded(px(theme.radius.control))
            .p(px(theme.space.sm))
            .gap(px(theme.space.xs))
            .bg(self.background.unwrap_or(theme.color.surface_alt.hsla()))
            .child(header)
            .child(
                gpui::div()
                    .min_w_0()
                    .max_h(self.max_height)
                    .overflow_scrollbar()
                    .id((self.id, "code-scroll"))
                    .child(text(theme, TextRole::Monospace, self.source).whitespace_nowrap()),
            )
    }
}

/// A list item with optional leading and trailing elements.
#[derive(IntoElement)]
pub struct Item {
    title: SharedString,
    detail: Option<SharedString>,
    leading: Option<AnyElement>,
    trailing: Option<AnyElement>,
    padding: Option<gpui::Pixels>,
}

impl Item {
    #[must_use]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            detail: None,
            leading: None,
            trailing: None,
            padding: None,
        }
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    #[must_use]
    pub fn leading(mut self, leading: impl IntoElement) -> Self {
        self.leading = Some(leading.into_any_element());
        self
    }

    #[must_use]
    pub fn trailing(mut self, trailing: impl IntoElement) -> Self {
        self.trailing = Some(trailing.into_any_element());
        self
    }

    #[must_use]
    pub fn padding(mut self, padding: impl Into<gpui::Pixels>) -> Self {
        self.padding = Some(padding.into());
        self
    }
}

impl RenderOnce for Item {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = active(cx);
        let mut labels = gpui::div()
            .v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(theme.space.xxs));
        labels = labels.child(text(theme, TextRole::Body, self.title));
        if let Some(detail) = self.detail {
            labels = labels.child(text(theme, TextRole::Caption, detail));
        }
        gpui::div()
            .h_flex()
            .w_full()
            .gap(px(theme.space.xs))
            .p(self.padding.unwrap_or(px(theme.space.sm)))
            .children(self.leading)
            .child(labels)
            .children(self.trailing)
    }
}
