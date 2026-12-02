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
    ClickEvent, ElementId, IntoElement, Pixels, SharedString, Styled as _, Window,
};
use gamemanager_ui_theme::Color;

use crate::style::Style;
use crate::theme::{ColorExt as _, UiTheme};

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

/// The filled accent pair behind a chosen option.
///
/// A selected control must read as chosen in every palette. The neutral
/// pressed surface is too close to the resting outline, so selection borrows
/// the same accent and on-accent pair as a filled action instead.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SelectedPalette {
    fill: Color,
    text: Color,
}

fn selected_palette(theme: &UiTheme) -> SelectedPalette {
    SelectedPalette {
        fill: theme.color.accent,
        text: theme.color.on_accent,
    }
}

/// Applies the shared selected treatment to a native button.
///
/// Both [`AppButton`] and the navigation menu bar use this so a chosen control
/// paints one accent pair instead of drifting between local variants.
pub(super) fn apply_selected_style(button: Button, theme: &UiTheme) -> Button {
    let palette = selected_palette(theme);
    button
        .bg(palette.fill.hsla())
        .border_color(palette.fill.hsla())
        .text_color(palette.text.hsla())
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
        let selected = self.selected
            && !self.disabled
            && self.custom.is_none()
            && matches!(
                self.tone,
                ButtonTone::Secondary | ButtonTone::Outline | ButtonTone::Ghost
            );
        if selected {
            button = apply_selected_style(button, theme);
        }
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
                    .unwrap_or(ButtonRounded::Size(theme.button_radius)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palettes::Theme;

    #[test]
    fn selected_options_bind_to_the_accent_pair_in_every_style_and_theme() {
        for style in [Style::Fluent, Style::Base, Style::GitHub] {
            for theme in Theme::ALL {
                let ui = UiTheme::new(style, theme);
                let selected = selected_palette(&ui);
                assert_eq!(selected.fill, ui.color.accent);
                assert_eq!(selected.text, ui.color.on_accent);
                assert_ne!(
                    selected.fill,
                    ui.color.surface_pressed,
                    "{style:?} {} selected buttons fell back to the neutral pressed surface",
                    theme.label()
                );
            }
        }
    }
}
