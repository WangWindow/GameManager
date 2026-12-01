//! Surfaces, rows, badges, and feedback shared by the project's control styles.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{ActiveTheme as _, Icon, StyledExt as _};
use gamemanager_ui_kit::backend::{
    AnyElement, FontWeight, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, Styled as _,
    Window, px,
};

use crate::style::{GroupHeader, Style};
use crate::theme::{ColorExt, UiTheme, active};

/// Semantic tone for badges, callouts, and status copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
    Warning,
    Danger,
    Info,
}

impl Tone {
    #[must_use]
    pub fn color(self, theme: &UiTheme) -> Hsla {
        match self {
            Self::Neutral => theme.color.text_secondary.hsla(),
            Self::Accent => theme.color.accent_text.hsla(),
            Self::Success => theme.color.success_text.hsla(),
            Self::Warning => theme.color.warning_text.hsla(),
            Self::Danger => theme.color.danger_text.hsla(),
            Self::Info => theme.color.info_text.hsla(),
        }
    }

    #[must_use]
    pub fn soft(self, theme: &UiTheme) -> Hsla {
        match self {
            Self::Neutral => theme.color.surface_hover.hsla(),
            Self::Accent => theme.color.accent_soft.hsla(),
            Self::Success => theme.color.success_soft.hsla(),
            Self::Warning => theme.color.warning_soft.hsla(),
            Self::Danger => theme.color.danger_soft.hsla(),
            Self::Info => theme.color.info_soft.hsla(),
        }
    }
}

/// A bordered surface that groups related controls.
#[derive(Default, IntoElement)]
pub struct Card {
    padding: Option<Pixels>,
    selected: bool,
    background: Option<Hsla>,
    border: Option<Hsla>,
    rounded: Option<Pixels>,
    shadow: Option<bool>,
    children: Vec<AnyElement>,
}

impl Card {
    #[must_use]
    pub fn new() -> Self {
        Self {
            padding: None,
            selected: false,
            background: None,
            border: None,
            rounded: None,
            shadow: None,
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn padding(mut self, padding: impl Into<Pixels>) -> Self {
        self.padding = Some(padding.into());
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Override the preset surface color for this instance.
    #[must_use]
    pub fn background(mut self, color: impl Into<Hsla>) -> Self {
        self.background = Some(color.into());
        self
    }

    /// Override the preset border color for this instance.
    #[must_use]
    pub fn border_color(mut self, color: impl Into<Hsla>) -> Self {
        self.border = Some(color.into());
        self
    }

    /// Override the preset corner radius for this instance.
    #[must_use]
    pub fn rounded(mut self, radius: impl Into<Pixels>) -> Self {
        self.rounded = Some(radius.into());
        self
    }

    /// Force the preset elevation on or off for this instance.
    #[must_use]
    pub fn shadow(mut self, shadow: bool) -> Self {
        self.shadow = Some(shadow);
        self
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = active(cx);
        let mut card = gpui::div()
            .v_flex()
            .w_full()
            .p(self.padding.unwrap_or(theme.card_padding))
            .gap(px(theme.space.md))
            .rounded(self.rounded.unwrap_or_else(|| px(theme.radius.card)))
            .border_1()
            .border_color(
                self.border
                    .unwrap_or_else(|| surface_border(theme, self.selected)),
            )
            .bg(self
                .background
                .unwrap_or_else(|| theme.color.surface.hsla()));
        if self.shadow.unwrap_or(theme.card_shadow) {
            card = card.shadow_sm();
        }
        card.children(self.children)
    }
}

/// The default outline for a card-like surface.
///
/// Fluent keeps the edge quieter than the content; shadcn and GitHub use the
/// regular border because their cards are either elevated or markedly compact.
fn surface_border(theme: &UiTheme, selected: bool) -> Hsla {
    if selected {
        return theme.color.accent.hsla();
    }
    match theme.style {
        Style::Fluent => theme.color.border_subtle.hsla(),
        Style::ShadcnBase | Style::GitHub => theme.color.border.hsla(),
    }
}

/// Supporting copy at the smallest permitted size.
#[must_use]
pub fn hint(theme: &UiTheme, text: impl Into<gpui::SharedString>) -> AnyElement {
    gpui::div()
        .text_size(px(theme.text.caption))
        .line_height(px(17.0))
        .text_color(theme.color.text_tertiary.hsla())
        .child(text.into())
        .into_any_element()
}

#[must_use]
pub fn divider(theme: &UiTheme) -> AnyElement {
    gpui::div()
        .h(px(1.0))
        .w_full()
        .bg(theme.color.border_subtle.hsla())
        .into_any_element()
}

/// A compact status label. Color is never the only signal: the text states it.
#[must_use]
pub fn badge(theme: &UiTheme, tone: Tone, text: impl Into<gpui::SharedString>) -> gpui::Div {
    let color = tone.color(theme);
    let background = tone.soft(theme);
    gpui::div()
        .h_flex()
        .flex_shrink_0()
        .items_center()
        .gap(px(5.0))
        .h(px(20.0))
        .px(px(8.0))
        .rounded_full()
        .bg(background)
        .text_size(px(theme.text.caption))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(text.into())
}

/// A rounded icon tile used at the start of cards and page headers.
#[must_use]
pub fn icon_tile(theme: &UiTheme, icon: IconName, tone: Tone, size: f32) -> AnyElement {
    gpui::div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(theme.radius.card))
        .bg(tone.soft(theme))
        .child(
            Icon::new(icon)
                .size(px(size * 0.46))
                .text_color(tone.color(theme)),
        )
        .into_any_element()
}

/// A labelled block of settings rows.
pub fn settings_group(
    theme: &UiTheme,
    title: impl Into<gpui::SharedString>,
    rows: impl IntoIterator<Item = AnyElement>,
) -> AnyElement {
    let title = title.into();
    let rows: Vec<_> = rows.into_iter().collect();
    let mut body = gpui::div().v_flex().w_full();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            body = body.child(divider(theme));
        }
        body = body.child(row);
    }

    let mut group = gpui::div()
        .v_flex()
        .w_full()
        .rounded(px(theme.radius.card))
        .border_1()
        .border_color(surface_border(theme, false))
        .bg(theme.color.surface.hsla())
        .overflow_hidden();
    if theme.card_shadow {
        group = group.shadow_sm();
    }

    match theme.group_header {
        GroupHeader::Above => gpui::div()
            .v_flex()
            .w_full()
            .gap(px(theme.space.xs))
            .child(group_title(theme, title))
            .child(group.child(body))
            .into_any_element(),
        GroupHeader::Inset => group
            .child(
                gpui::div()
                    .w_full()
                    .px(px(theme.space.md))
                    .py(px(theme.space.xs))
                    .bg(theme.color.surface_alt.hsla())
                    .border_b_1()
                    .border_color(theme.color.border_subtle.hsla())
                    .child(group_title(theme, title)),
            )
            .child(body)
            .into_any_element(),
    }
}

fn group_title(theme: &UiTheme, title: gpui::SharedString) -> gpui::Div {
    gpui::div()
        .text_size(px(theme.text.label))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.color.text_secondary.hsla())
        .child(title)
}

/// One row of a settings group. The control sits on the trailing edge.
pub fn setting_row(
    theme: &UiTheme,
    title: impl Into<gpui::SharedString>,
    description: Option<impl Into<gpui::SharedString>>,
    control: impl IntoElement,
) -> AnyElement {
    let mut text = gpui::div().v_flex().flex_1().min_w_0().gap(px(3.0)).child(
        gpui::div()
            .text_size(px(theme.text.body))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.color.text.hsla())
            .child(title.into()),
    );
    if let Some(description) = description {
        text = text.child(hint(theme, description));
    }
    gpui::div()
        .h_flex()
        .w_full()
        .items_center()
        .gap(px(theme.space.lg))
        .px(px(theme.space.md))
        .py(theme.row_padding_y)
        .child(text)
        .child(gpui::div().flex_shrink_0().child(control))
        .into_any_element()
}

/// A full-width message for a non-blocking state.
#[must_use]
pub fn info_callout(
    theme: &UiTheme,
    tone: Tone,
    text: impl Into<gpui::SharedString>,
) -> AnyElement {
    gpui::div()
        .h_flex()
        .w_full()
        .items_start()
        .gap(px(theme.space.xs))
        .p(px(theme.space.sm))
        .rounded(px(theme.radius.control))
        .border_1()
        .border_color(tone.color(theme).alpha(0.40))
        .bg(tone.soft(theme))
        .child(
            Icon::new(match tone {
                Tone::Success => IconName::CircleCheck,
                Tone::Warning => IconName::TriangleAlert,
                Tone::Danger => IconName::CircleAlert,
                Tone::Info | Tone::Accent | Tone::Neutral => IconName::Info,
            })
            .size(px(16.0))
            .text_color(tone.color(theme)),
        )
        .child(
            gpui::div()
                .flex_1()
                .min_w_0()
                .text_size(px(theme.text.label))
                .line_height(px(18.0))
                .text_color(tone.color(theme))
                .child(text.into()),
        )
        .into_any_element()
}

/// A centered placeholder for an empty collection.
pub fn empty_state(
    theme: &UiTheme,
    icon: IconName,
    title: impl Into<gpui::SharedString>,
    description: impl Into<gpui::SharedString>,
    action: Option<AnyElement>,
) -> AnyElement {
    let mut content = gpui::div()
        .v_flex()
        .items_center()
        .justify_center()
        .gap(px(theme.space.sm))
        .py(px(theme.space.xxl))
        .child(
            gpui::div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(56.0))
                .rounded_full()
                .bg(theme.color.surface_alt.hsla())
                .border_1()
                .border_color(theme.color.border_subtle.hsla())
                .child(
                    Icon::new(icon)
                        .size(px(24.0))
                        .text_color(theme.color.text_tertiary.hsla()),
                ),
        )
        .child(
            gpui::div()
                .text_size(px(theme.text.subtitle))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.color.text.hsla())
                .child(title.into()),
        )
        .child(
            gpui::div()
                .max_w(px(420.0))
                .text_center()
                .text_size(px(theme.text.label))
                .line_height(px(19.0))
                .text_color(theme.color.text_secondary.hsla())
                .child(description.into()),
        );
    if let Some(action) = action {
        content = content.child(gpui::div().pt(px(theme.space.xxs)).child(action));
    }
    gpui::div()
        .w_full()
        .rounded(px(theme.radius.card))
        .border_1()
        .border_dashed()
        .border_color(theme.color.border.hsla())
        .child(content)
        .into_any_element()
}

/// Re-export the kit theme getter for call sites that already import surfaces.
pub fn kit_theme(cx: &gpui::App) -> &gpui::component::Theme {
    cx.theme()
}
