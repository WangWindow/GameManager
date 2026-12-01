//! Themed buttons with icon-first defaults and mandatory accessible names.

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::button::{
    Button, ButtonCustomVariant, ButtonRounded, ButtonVariants as _,
};
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Selectable as _, Sizable as _,
};
use gamemanager_ui_kit::backend::{
    ClickEvent, ElementId, IntoElement, Pixels, SharedString, Styled as _, Window, px,
};

use crate::style::Style;

/// The visual weight of an action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonTone {
    /// Filled accent, for the one primary action in a view.
    Primary,
    /// Filled neutral, for a strong secondary action.
    Secondary,
    /// A quiet surface with a border.
    Outline,
    /// No chrome until hovered. The default for icon toolbars.
    #[default]
    Ghost,
    /// Text-only, for low-emphasis inline actions.
    Text,
    /// Destructive action.
    Danger,
}

/// A themed button that keeps labels, tooltips, and accessible names aligned.
#[derive(Clone, IntoElement)]
pub struct AppButton {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<IconName>,
    tone: ButtonTone,
    small: bool,
    disabled: bool,
    selected: bool,
    tooltip: Option<SharedString>,
    aria_label: Option<SharedString>,
    rounded: Option<ButtonRounded>,
    height: Option<Pixels>,
    custom: Option<ButtonCustomVariant>,
    on_click: Option<crate::ClickHandler>,
}

impl AppButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            tone: ButtonTone::Ghost,
            small: false,
            disabled: false,
            selected: false,
            tooltip: None,
            aria_label: None,
            rounded: None,
            height: None,
            custom: None,
            on_click: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn primary(mut self) -> Self {
        self.tone = ButtonTone::Primary;
        self
    }

    #[must_use]
    pub fn secondary(mut self) -> Self {
        self.tone = ButtonTone::Secondary;
        self
    }

    #[must_use]
    pub fn ghost(mut self) -> Self {
        self.tone = ButtonTone::Ghost;
        self
    }

    #[must_use]
    pub fn outline(mut self) -> Self {
        self.tone = ButtonTone::Outline;
        self
    }

    #[must_use]
    pub fn text(mut self) -> Self {
        self.tone = ButtonTone::Text;
        self
    }

    #[must_use]
    pub fn danger(mut self) -> Self {
        self.tone = ButtonTone::Danger;
        self
    }

    #[must_use]
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Shown on hover and reused as the accessible name when no label exists.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Overrides the accessible name without changing visible text.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Override the preset corner radius for this instance.
    #[must_use]
    pub fn rounded(mut self, rounded: impl Into<ButtonRounded>) -> Self {
        self.rounded = Some(rounded.into());
        self
    }

    /// Override the preset control height for this instance.
    #[must_use]
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Override the preset colors for this instance.
    #[must_use]
    pub fn custom(mut self, custom: ButtonCustomVariant) -> Self {
        self.custom = Some(custom);
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    fn accessible_name(&self) -> Option<SharedString> {
        self.aria_label
            .clone()
            .or_else(|| self.label.clone())
            .or_else(|| self.tooltip.clone())
    }
}

impl gpui::RenderOnce for AppButton {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = crate::theme::active(cx);
        let accessible_name = self.accessible_name();
        let mut button = Button::new(self.id);
        if let Some(label) = self.label {
            button = button.label(label);
        }
        if let Some(icon) = self.icon {
            button = button.icon(Icon::new(icon));
        }
        button = match self.tone {
            ButtonTone::Primary => button.primary(),
            ButtonTone::Secondary => button.secondary(),
            ButtonTone::Outline => button.outline(),
            ButtonTone::Ghost => button.ghost(),
            ButtonTone::Text => button.text(),
            ButtonTone::Danger if theme.style == Style::GitHub && self.custom.is_none() => {
                button.danger().outline()
            }
            ButtonTone::Danger => button.danger(),
        };
        if self.small {
            button = button.small();
        } else {
            button = button.h(self.height.unwrap_or(theme.control_height));
        }
        if let Some(height) = self.height {
            button = button.h(height);
        }
        button = button
            .rounded(
                self.rounded
                    .unwrap_or_else(|| ButtonRounded::Size(px(theme.radius.control))),
            )
            .disabled(self.disabled)
            .selected(self.selected);
        if let Some(custom) = self.custom {
            button = button.custom(custom);
        }
        if let Some(tooltip) = self.tooltip {
            button = button.tooltip(tooltip);
        }
        if let Some(name) = accessible_name {
            button = button.accessibility_label(name);
        }
        if let Some(on_click) = self.on_click {
            button = button.on_click(move |event, window, cx| on_click(event, window, cx));
        }
        button
    }
}
