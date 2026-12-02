//! Binds a widget style and a color palette to project and native controls.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::component::{Theme as KitTheme, ThemeMode};
use gamemanager_ui_kit::backend::{Anchor, App, Global, Hsla, Pixels, px};

use gamemanager_ui_theme::{Color, Palette, Theme};

use crate::style::{DesignTokens, GroupHeader, Radius, Spacing, Style, SwitchMetrics, TypeScale};

/// Convert a project sRGB token into GPUI's HSLA color.
pub trait ColorExt {
    fn hsla(self) -> Hsla;
}

impl ColorExt for Color {
    fn hsla(self) -> Hsla {
        gpui::rgba(self.value()).into()
    }
}

/// Height of the desktop's bottom status bar.
///
/// The status bar and the toast placement share this value so a notification
/// never rests on top of the status line.
pub const STATUS_BAR_HEIGHT: Pixels = px(30.0);

/// The GPUI global for the resolved project tokens.
#[derive(Clone, Copy, Debug)]
pub struct UiTheme {
    pub style: Style,
    pub color: Palette,
    pub radius: Radius,
    pub space: Spacing,
    pub text: TypeScale,
    pub control_height: Pixels,
    pub button_radius: Pixels,
    pub card_padding: Pixels,
    pub row_padding_y: Pixels,
    pub switch: SwitchMetrics,
    pub group_header: GroupHeader,
    pub card_shadow: bool,
}

impl Global for UiTheme {}

impl UiTheme {
    /// Resolves independent widget style and color choices.
    #[must_use]
    pub fn new(style: Style, theme: Theme) -> Self {
        let tokens = DesignTokens::for_style(style);
        Self {
            style,
            color: theme.palette(),
            radius: tokens.radius,
            space: tokens.space,
            text: tokens.text,
            control_height: px(tokens.control_height),
            button_radius: px(tokens.button_radius),
            card_padding: px(tokens.card_padding),
            row_padding_y: px(tokens.row_padding_y),
            switch: tokens.switch,
            group_header: tokens.group_header,
            card_shadow: tokens.card_shadow,
        }
    }

    /// The switch colors for the active style and palette.
    ///
    /// The thumb changes with the state, like a shadcn switch: a light thumb
    /// on the dark unchecked track and a dark thumb on the light checked track
    /// in a dark palette, reversed in a light one. A single thumb token cannot
    /// keep both pairs legible, so the renderer uses these resolved pairs.
    #[must_use]
    pub fn switch_colors(&self) -> SwitchColors {
        let palette = self.color;
        let (track_on, thumb_on) = match self.style {
            Style::GitHub => (palette.success, palette.on_success),
            Style::Fluent | Style::Base => (palette.accent, palette.on_accent),
        };
        let track_off = match self.style {
            Style::Fluent => palette.border_strong,
            Style::Base => palette.field_border,
            Style::GitHub => palette.surface_pressed,
        };
        SwitchColors {
            track_off,
            track_on,
            thumb_off: palette.text,
            thumb_on,
        }
    }
}

/// The four painted colors of a switch, independent of palette mutations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwitchColors {
    pub track_off: Color,
    pub track_on: Color,
    pub thumb_off: Color,
    pub thumb_on: Color,
}

/// Returns the active resolved theme. Call [`install`] before opening a window.
#[must_use]
pub fn active(cx: &App) -> &UiTheme {
    cx.global::<UiTheme>()
}

/// Installs a widget style and color palette and projects both onto GPUI Kit.
pub fn install(cx: &mut App, style: Style, theme: Theme) {
    install_configuration(cx, UiTheme::new(style, theme));
}

/// Installs resolved tokens, including app-wide overrides to either axis.
pub fn install_configuration(cx: &mut App, theme: UiTheme) {
    cx.set_global(theme);

    KitTheme::change(
        if theme.color.appearance.is_dark() {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    KitTheme::update(cx, |kit| project_onto_kit(kit, theme));
}

fn project_onto_kit(kit: &mut KitTheme, theme: UiTheme) {
    let palette = theme.color;
    let colors = &mut kit.colors;
    let c = |color: Color| color.hsla();

    colors.background = c(palette.canvas);
    colors.foreground = c(palette.text);
    colors.border = c(palette.border);
    colors.input = c(palette.field_border);
    colors.ring = c(palette.focus_ring);
    colors.caret = c(palette.accent);
    kit.transparent = c(palette.canvas).alpha(0.0);

    colors.muted = c(palette.surface_alt);
    colors.muted_foreground = c(palette.text_tertiary);
    colors.selection = c(palette.selection);
    colors.overlay = c(palette.overlay);
    // The client frame already sits inside the compositor's rounded window
    // shadow; a strong 1px line here reads as an unwanted white outline around
    // the whole app, especially once GNOME clips the corners. Keep the frame
    // defined but quieter than `border_strong`.
    colors.window_border = c(palette.border_subtle);
    colors.drag_border = c(palette.accent);
    colors.drop_target = c(palette.accent_soft);

    colors.group_box = c(palette.surface);
    colors.group_box_foreground = c(palette.text);
    colors.accordion = c(palette.surface);
    colors.popover = c(palette.surface_raised);
    colors.popover_foreground = c(palette.text);

    colors.primary = c(palette.accent);
    colors.primary_hover = c(palette.accent_hover);
    colors.primary_active = c(palette.accent_pressed);
    colors.primary_foreground = c(palette.on_accent);
    colors.accent = c(palette.surface_hover);
    colors.accent_foreground = c(palette.text);

    colors.secondary = c(palette.surface_hover);
    colors.secondary_hover = c(palette.surface_pressed);
    colors.secondary_active = c(palette.surface_pressed);
    colors.secondary_foreground = c(palette.text);

    colors.button = c(palette.surface_hover);
    colors.button_hover = c(palette.surface_pressed);
    colors.button_active = c(palette.surface_pressed);
    colors.button_foreground = c(palette.text);

    let (primary, hover, pressed, on_primary) = if theme.style == Style::GitHub {
        (
            palette.success,
            palette.success_hover,
            palette.success_pressed,
            palette.on_success,
        )
    } else {
        (
            palette.accent,
            palette.accent_hover,
            palette.accent_pressed,
            palette.on_accent,
        )
    };
    colors.button_primary = c(primary);
    colors.button_primary_hover = c(hover);
    colors.button_primary_active = c(pressed);
    colors.button_primary_foreground = c(on_primary);

    colors.button_secondary = c(palette.surface_hover);
    colors.button_secondary_hover = c(palette.surface_pressed);
    colors.button_secondary_active = c(palette.surface_pressed);
    colors.button_secondary_foreground = c(palette.text);

    colors.danger = c(palette.danger);
    colors.danger_hover = c(palette.danger_hover);
    colors.danger_active = c(palette.danger_pressed);
    colors.danger_foreground = c(palette.on_danger);
    colors.button_danger = c(palette.danger);
    colors.button_danger_hover = c(palette.danger_hover);
    colors.button_danger_active = c(palette.danger_pressed);
    colors.button_danger_foreground = c(palette.on_danger);

    colors.success = c(palette.success);
    colors.success_hover = c(palette.success_hover);
    colors.success_active = c(palette.success_pressed);
    colors.success_foreground = c(palette.on_success);
    colors.button_success = c(palette.success);
    colors.button_success_hover = c(palette.success_hover);
    colors.button_success_active = c(palette.success_pressed);
    colors.button_success_foreground = c(palette.on_success);

    colors.warning = c(palette.warning);
    colors.warning_hover = c(palette.warning_hover);
    colors.warning_active = c(palette.warning_pressed);
    colors.warning_foreground = c(palette.on_warning);
    colors.button_warning = c(palette.warning);
    colors.button_warning_hover = c(palette.warning_hover);
    colors.button_warning_active = c(palette.warning_pressed);
    colors.button_warning_foreground = c(palette.on_warning);

    colors.info = c(palette.info);
    colors.info_hover = c(palette.info_hover);
    colors.info_active = c(palette.info);
    colors.info_foreground = c(palette.on_info);
    colors.button_info = c(palette.info);
    colors.button_info_hover = c(palette.info_hover);
    colors.button_info_active = c(palette.info);
    colors.button_info_foreground = c(palette.on_info);

    colors.sidebar = c(palette.sidebar);
    colors.sidebar_foreground = c(palette.text_secondary);
    colors.sidebar_border = c(palette.border_subtle);
    colors.sidebar_accent = c(palette.sidebar_active);
    colors.sidebar_accent_foreground = c(palette.text);
    colors.sidebar_primary = c(palette.accent);
    colors.sidebar_primary_foreground = c(palette.on_accent);

    colors.title_bar = c(palette.title_bar);
    colors.title_bar_border = c(palette.border_subtle);
    colors.status_bar = c(palette.status_bar);
    colors.status_bar_border = c(palette.border_subtle);

    colors.list = c(palette.canvas);
    colors.list_hover = c(palette.surface_hover);
    colors.list_active = c(palette.accent_soft);
    colors.list_active_border = c(palette.accent);
    colors.list_even = c(palette.surface);
    colors.list_head = c(palette.surface);
    colors.list_highlight_foreground = c(palette.accent);
    colors.table = c(palette.canvas);
    colors.table_hover = c(palette.surface_hover);
    colors.table_active = c(palette.accent_soft);
    colors.table_active_border = c(palette.accent);
    colors.table_even = c(palette.surface);
    colors.table_head = c(palette.surface);
    colors.table_head_foreground = c(palette.text_secondary);
    colors.table_row_border = c(palette.border_subtle);
    colors.table_foot = c(palette.surface);
    colors.table_foot_foreground = c(palette.text_secondary);

    colors.tab = c(palette.canvas);
    colors.tab_foreground = c(palette.text_secondary);
    colors.tab_active = c(palette.surface);
    colors.tab_active_foreground = c(palette.text);
    colors.tab_bar = c(palette.canvas_alt);
    colors.tab_bar_segmented = c(palette.surface_hover);

    colors.scrollbar = c(palette.canvas).alpha(0.0);
    colors.scrollbar_thumb = c(palette.border_strong).alpha(0.7);
    colors.scrollbar_thumb_hover = c(palette.border_strong);

    colors.skeleton = c(palette.surface_hover);
    // The project Switch resolves a state-dependent thumb pair in
    // `UiTheme::switch_colors`; these fields remain the unchecked fallback for
    // native switches.
    colors.switch = c(palette.field_border);
    colors.switch_thumb = c(palette.text);
    colors.slider_bar = c(palette.accent);
    colors.slider_thumb = c(palette.on_accent);
    colors.progress_bar = c(palette.accent);

    colors.link = c(palette.accent_text);
    colors.link_hover = c(palette.accent_hover);
    colors.link_active = c(palette.accent_pressed);
    colors.description_list_label = c(palette.surface);
    colors.description_list_label_foreground = c(palette.text_secondary);

    colors.chart_1 = c(palette.accent);
    colors.chart_2 = c(palette.info);
    colors.chart_3 = c(palette.success);
    colors.chart_4 = c(palette.warning);
    colors.chart_5 = c(palette.danger);
    colors.chart_bullish = c(palette.success);
    colors.chart_bearish = c(palette.danger);
    colors.chart_grid = c(palette.border_subtle);

    kit.radius = px(theme.radius.control);
    kit.radius_lg = px(theme.radius.card);
    // GNOME's rounded-window-corners extension owns the outer corner clip, so
    // the client surface stays square and avoids a second, competing radius.
    kit.window_radius = px(0.0);
    // Fluent and GitHub are flat control languages; Base is the elevated one.
    kit.shadow = theme.style == Style::Base;
    kit.focus_ring = true;
    // Toasts live in the bottom-right corner so transient status does not
    // compete with the title bar, search, or the top of an open dialog. The
    // stack anchors to the window's bottom edge, so reserve the status bar
    // plus the usual edge gap; otherwise a resting toast covers the status
    // line along the right side of the window.
    kit.notification.placement = Anchor::BottomRight;
    kit.notification.margins.bottom = STATUS_BAR_HEIGHT + px(16.0);
    // Upstream also slides a bottom-anchored toast by up to 96px while it
    // enters or leaves, and exposes no clip or motion override for that
    // transition. Sizing the margin for the resting card keeps the status bar
    // readable; a 96px larger margin would leave a permanent empty band.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linear(channel: u8) -> f32 {
        let channel = f32::from(channel) / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    /// WCAG 2.x relative luminance in sRGB.
    fn luminance(color: Color) -> f32 {
        let (red, green, blue, _) = color.channels();
        0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
    }

    fn contrast(foreground: Color, background: Color) -> f32 {
        let a = luminance(foreground);
        let b = luminance(background);
        let (lighter, darker) = if a >= b { (a, b) } else { (b, a) };
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn color_conversion_preserves_srgb_components() {
        let color = Color::rgb(0x0f6cbd);
        let hsla = color.hsla();
        let rgb = hsla.to_rgb();
        assert!((rgb.r * 255.0 - 15.0).abs() < 1.0);
        assert!((rgb.g * 255.0 - 108.0).abs() < 1.0);
        assert!((rgb.b * 255.0 - 189.0).abs() < 1.0);
        assert!((rgb.a - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn widget_style_and_color_theme_resolve_independently() {
        let fluent = UiTheme::new(Style::Fluent, Theme::NeutralDark);
        let base = UiTheme::new(Style::Base, Theme::NeutralDark);
        assert_eq!(fluent.color, base.color);
        assert_ne!(fluent.radius.card, base.radius.card);
        let github_light = UiTheme::new(Style::Base, Theme::GitHubLight);
        assert_eq!(base.radius, github_light.radius);
        assert_ne!(base.color.canvas, github_light.color.canvas);
    }

    #[test]
    fn github_binds_primary_button_to_success_without_recoloring_the_palette() {
        let theme = UiTheme::new(Style::GitHub, Theme::NeutralDark);
        let mut native = KitTheme::default();
        project_onto_kit(&mut native, theme);
        assert_eq!(native.colors.button_primary, theme.color.success.hsla());
        assert_eq!(native.colors.primary, theme.color.accent.hsla());
        assert_eq!(native.colors.background, theme.color.canvas.hsla());
    }

    #[test]
    fn styles_change_switch_treatment_without_changing_the_palette() {
        let fluent = UiTheme::new(Style::Fluent, Theme::NeutralDark);
        let base = UiTheme::new(Style::Base, Theme::NeutralDark);
        let github = UiTheme::new(Style::GitHub, Theme::NeutralDark);

        assert_eq!(fluent.color, base.color);
        assert_eq!(base.color, github.color);
        assert_ne!(fluent.switch, base.switch);
        assert_ne!(base.switch, github.switch);
        assert_ne!(fluent.button_radius, base.button_radius);
        assert_ne!(fluent.button_radius, github.button_radius);
        assert_ne!(fluent.card_padding, base.card_padding);
        assert_ne!(fluent.row_padding_y, base.row_padding_y);
        assert_ne!(fluent.group_header, github.group_header);

        assert_eq!(base.switch_colors().track_on, base.color.accent);
        assert_eq!(github.switch_colors().track_on, github.color.success);
    }

    #[test]
    fn switch_pairs_meet_non_text_contrast_in_every_palette_and_style() {
        for theme in Theme::ALL {
            for style in [Style::Fluent, Style::Base, Style::GitHub] {
                let ui = UiTheme::new(style, theme);
                let colors = ui.switch_colors();
                for (state, thumb, track) in [
                    ("off", colors.thumb_off, colors.track_off),
                    ("on", colors.thumb_on, colors.track_on),
                ] {
                    let ratio = contrast(thumb, track);
                    assert!(
                        ratio >= 3.0,
                        "{} {style:?} switch {state} thumb/track contrast was {ratio:.2}:1",
                        theme.label()
                    );
                }
            }
        }
    }

    #[test]
    fn flat_and_elevated_styles_project_to_the_native_shadow_switch() {
        for style in [Style::Fluent, Style::Base, Style::GitHub] {
            let mut native = KitTheme::default();
            project_onto_kit(&mut native, UiTheme::new(style, Theme::NeutralDark));
            assert_eq!(native.shadow, style == Style::Base);
        }
    }

    #[test]
    fn toasts_project_to_the_bottom_right_above_the_status_bar() {
        let mut native = KitTheme::default();
        project_onto_kit(&mut native, UiTheme::new(Style::Base, Theme::NeutralDark));
        assert_eq!(native.notification.placement, Anchor::BottomRight);
        assert_eq!(
            native.notification.margins.bottom,
            STATUS_BAR_HEIGHT + px(16.0)
        );
        assert!(
            native.notification.margins.bottom > STATUS_BAR_HEIGHT,
            "a resting toast must clear the status bar"
        );
    }

    #[test]
    fn window_border_is_quieter_than_the_strong_border_in_every_theme() {
        for theme in Theme::ALL {
            let palette = theme.palette();
            let mut native = KitTheme::default();
            project_onto_kit(&mut native, UiTheme::new(Style::Base, theme));
            assert_eq!(native.colors.window_border, palette.border_subtle.hsla());
            let quiet = contrast(palette.border_subtle, palette.canvas);
            let strong = contrast(palette.border_strong, palette.canvas);
            assert!(
                quiet < strong,
                "{} window border was not quieter: {quiet:.2}:1 vs {strong:.2}:1",
                theme.label()
            );
            assert!(
                quiet < 1.5,
                "{} window border still reads as a line: {quiet:.2}:1",
                theme.label()
            );
        }
    }
}
