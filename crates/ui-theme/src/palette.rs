//! Resolved semantic colors for every supported theme.

use crate::{Appearance, Color, Theme};

/// Semantic color tokens shared by every project control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub theme: Theme,
    pub appearance: Appearance,
    /// The application canvas behind every surface.
    pub canvas: Color,
    /// A quieter canvas for tab strips and inset regions.
    pub canvas_alt: Color,
    /// The primary card and dialog surface.
    pub surface: Color,
    /// A raised surface for menus and floating layers.
    pub surface_raised: Color,
    /// An inset surface for code, previews, and nested lists.
    pub surface_alt: Color,
    /// Hover tint for interactive surfaces.
    pub surface_hover: Color,
    /// Pressed or selected surface tint.
    pub surface_pressed: Color,
    pub sidebar: Color,
    pub sidebar_hover: Color,
    pub sidebar_active: Color,
    pub title_bar: Color,
    pub status_bar: Color,
    /// Border of an editable field.
    pub field_border: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub border_strong: Color,
    /// Primary text.
    pub text: Color,
    /// Secondary text for labels and supporting copy.
    pub text_secondary: Color,
    /// Tertiary text for metadata and hints.
    pub text_tertiary: Color,
    pub text_disabled: Color,
    /// Brand or primary action color.
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_pressed: Color,
    pub on_accent: Color,
    /// Accent ink for text on neutral or soft surfaces.
    pub accent_text: Color,
    /// Translucent accent wash for selected rows and icon tiles.
    pub accent_soft: Color,
    pub focus_ring: Color,
    pub success: Color,
    pub success_hover: Color,
    pub success_pressed: Color,
    pub on_success: Color,
    /// Semantic ink for text on neutral or soft surfaces.
    pub success_text: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_hover: Color,
    pub warning_pressed: Color,
    pub on_warning: Color,
    pub warning_text: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_hover: Color,
    pub danger_pressed: Color,
    pub on_danger: Color,
    pub danger_text: Color,
    pub danger_soft: Color,
    pub info: Color,
    pub info_hover: Color,
    pub on_info: Color,
    pub info_text: Color,
    pub info_soft: Color,
    pub selection: Color,
    pub overlay: Color,
    pub shadow: Color,
    pub hover_overlay: Color,
    pub pressed_overlay: Color,
}

impl Palette {
    /// Resolve the semantic colors for a theme.
    #[must_use]
    pub fn new(theme: Theme) -> Self {
        let seeds = match theme {
            Theme::CatppuccinMocha => Seeds::catppuccin_mocha(),
            Theme::CatppuccinLatte => Seeds::catppuccin_latte(),
            Theme::NeutralDark => Seeds::neutral_dark(),
            Theme::NeutralLight => Seeds::neutral_light(),
            Theme::GitHubDark => Seeds::github_dark(),
            Theme::GitHubLight => Seeds::github_light(),
        };
        seeds.resolve(theme)
    }
}

/// A foreground/background pair plus its hover, pressed, and ink variants.
#[derive(Clone, Copy)]
struct Tone {
    base: Color,
    hover: Color,
    pressed: Color,
    ink: Color,
}

/// The theme-specific inputs. Aliases, translucent tints, and light/dark
/// foregrounds are derived once in [`Seeds::resolve`].
#[derive(Clone, Copy)]
struct Seeds {
    canvas: Color,
    canvas_alt: Color,
    surface: Color,
    surface_raised: Color,
    surface_alt: Color,
    surface_hover: Color,
    surface_pressed: Color,
    sidebar: Color,
    sidebar_hover: Color,
    sidebar_active: Color,
    title_bar: Color,
    status_bar: Color,
    field_border: Color,
    border: Color,
    border_subtle: Color,
    border_strong: Color,
    text: Color,
    text_secondary: Color,
    text_tertiary: Color,
    text_disabled: Color,
    accent: Tone,
    success: Tone,
    warning: Tone,
    danger: Tone,
    info: Tone,
    focus_ring: Color,
}

impl Seeds {
    fn resolve(self, theme: Theme) -> Palette {
        let appearance = theme.appearance();
        let on_tone = if appearance.is_dark() {
            self.canvas
        } else {
            Color::rgb(0xffffff)
        };
        let soft_alpha = if appearance.is_dark() { 20 } else { 22 };
        let selection_alpha = if appearance.is_dark() { 72 } else { 41 };
        let (overlay, shadow, hover_overlay, pressed_overlay) = if appearance.is_dark() {
            (
                Color::rgba(0x00, 0x00, 0x00, 0x99),
                Color::rgba(0x00, 0x00, 0x00, 0xa6),
                Color::rgba(0xff, 0xff, 0xff, 0x0a),
                Color::rgba(0xff, 0xff, 0xff, 0x14),
            )
        } else {
            (
                Color::rgba(0x00, 0x00, 0x00, 0x52),
                Color::rgba(0x00, 0x00, 0x00, 0x1f),
                Color::rgba(0x00, 0x00, 0x00, 0x08),
                Color::rgba(0x00, 0x00, 0x00, 0x10),
            )
        };

        Palette {
            theme,
            appearance,
            canvas: self.canvas,
            canvas_alt: self.canvas_alt,
            surface: self.surface,
            surface_raised: self.surface_raised,
            surface_alt: self.surface_alt,
            surface_hover: self.surface_hover,
            surface_pressed: self.surface_pressed,
            sidebar: self.sidebar,
            sidebar_hover: self.sidebar_hover,
            sidebar_active: self.sidebar_active,
            title_bar: self.title_bar,
            status_bar: self.status_bar,
            field_border: self.field_border,
            border: self.border,
            border_subtle: self.border_subtle,
            border_strong: self.border_strong,
            text: self.text,
            text_secondary: self.text_secondary,
            text_tertiary: self.text_tertiary,
            text_disabled: self.text_disabled,
            accent: self.accent.base,
            accent_hover: self.accent.hover,
            accent_pressed: self.accent.pressed,
            on_accent: on_tone,
            accent_text: self.accent.ink,
            accent_soft: self.accent.base.with_alpha(soft_alpha),
            focus_ring: self.focus_ring,
            success: self.success.base,
            success_hover: self.success.hover,
            success_pressed: self.success.pressed,
            on_success: on_tone,
            success_text: self.success.ink,
            success_soft: self.success.base.with_alpha(soft_alpha),
            warning: self.warning.base,
            warning_hover: self.warning.hover,
            warning_pressed: self.warning.pressed,
            on_warning: on_tone,
            warning_text: self.warning.ink,
            warning_soft: self.warning.base.with_alpha(soft_alpha),
            danger: self.danger.base,
            danger_hover: self.danger.hover,
            danger_pressed: self.danger.pressed,
            on_danger: on_tone,
            danger_text: self.danger.ink,
            danger_soft: self.danger.base.with_alpha(soft_alpha),
            info: self.info.base,
            info_hover: self.info.hover,
            on_info: on_tone,
            info_text: self.info.ink,
            info_soft: self.info.base.with_alpha(soft_alpha),
            selection: self.accent.base.with_alpha(selection_alpha),
            overlay,
            shadow,
            hover_overlay,
            pressed_overlay,
        }
    }

    fn catppuccin_mocha() -> Self {
        Self {
            canvas: Color::rgb(0x1e1e2e),
            canvas_alt: Color::rgb(0x181825),
            surface: Color::rgb(0x313244),
            surface_raised: Color::rgb(0x313244),
            surface_alt: Color::rgb(0x181825),
            surface_hover: Color::rgb(0x45475a),
            surface_pressed: Color::rgb(0x585b70),
            sidebar: Color::rgb(0x181825),
            sidebar_hover: Color::rgb(0x1e1e2e),
            sidebar_active: Color::rgb(0x313244),
            title_bar: Color::rgb(0x181825),
            status_bar: Color::rgb(0x181825),
            field_border: Color::rgb(0x585b70),
            border: Color::rgb(0x45475a),
            border_subtle: Color::rgb(0x313244),
            border_strong: Color::rgb(0x6c7086),
            text: Color::rgb(0xcdd6f4),
            text_secondary: Color::rgb(0xbac2de),
            text_tertiary: Color::rgb(0xa6adc8),
            text_disabled: Color::rgb(0x6c7086),
            accent: Tone {
                base: Color::rgb(0x89b4fa),
                hover: Color::rgb(0x9cc4ff),
                pressed: Color::rgb(0x74a0e8),
                ink: Color::rgb(0x89b4fa),
            },
            success: Tone {
                base: Color::rgb(0xa6e3a1),
                hover: Color::rgb(0xb9ecb5),
                pressed: Color::rgb(0x8fcf8b),
                ink: Color::rgb(0xa6e3a1),
            },
            warning: Tone {
                base: Color::rgb(0xf9e2af),
                hover: Color::rgb(0xfbe9c3),
                pressed: Color::rgb(0xe7cd92),
                ink: Color::rgb(0xf9e2af),
            },
            danger: Tone {
                base: Color::rgb(0xf38ba8),
                hover: Color::rgb(0xf7a3ba),
                pressed: Color::rgb(0xe07594),
                ink: Color::rgb(0xf38ba8),
            },
            info: Tone {
                base: Color::rgb(0x74c7ec),
                hover: Color::rgb(0x8fd3f2),
                pressed: Color::rgb(0x74c7ec),
                ink: Color::rgb(0x74c7ec),
            },
            focus_ring: Color::rgb(0x89b4fa),
        }
    }

    fn catppuccin_latte() -> Self {
        Self {
            canvas: Color::rgb(0xeff1f5),
            canvas_alt: Color::rgb(0xe6e9ef),
            surface: Color::rgb(0xffffff),
            surface_raised: Color::rgb(0xffffff),
            surface_alt: Color::rgb(0xe6e9ef),
            surface_hover: Color::rgb(0xeff1f5),
            surface_pressed: Color::rgb(0xccd0da),
            sidebar: Color::rgb(0xe6e9ef),
            sidebar_hover: Color::rgb(0xdce0e8),
            sidebar_active: Color::rgb(0xccd0da),
            title_bar: Color::rgb(0xe6e9ef),
            status_bar: Color::rgb(0xe6e9ef),
            field_border: Color::rgb(0xbcc0cc),
            border: Color::rgb(0xccd0da),
            border_subtle: Color::rgb(0xdce0e8),
            border_strong: Color::rgb(0xacb0be),
            text: Color::rgb(0x4c4f69),
            text_secondary: Color::rgb(0x5c5f77),
            text_tertiary: Color::rgb(0x62657b),
            text_disabled: Color::rgb(0x8c8fa1),
            accent: Tone {
                base: Color::rgb(0x1a60ef),
                hover: Color::rgb(0x1555c9),
                pressed: Color::rgb(0x0f47ab),
                ink: Color::rgb(0x1555c9),
            },
            success: Tone {
                base: Color::rgb(0x2f7d20),
                hover: Color::rgb(0x286c1b),
                pressed: Color::rgb(0x215c17),
                ink: Color::rgb(0x2a6f1d),
            },
            warning: Tone {
                base: Color::rgb(0x8a6100),
                hover: Color::rgb(0x755200),
                pressed: Color::rgb(0x604300),
                ink: Color::rgb(0x7a5400),
            },
            danger: Tone {
                base: Color::rgb(0xd20f39),
                hover: Color::rgb(0xb30d31),
                pressed: Color::rgb(0x950a28),
                ink: Color::rgb(0xa30d2c),
            },
            info: Tone {
                base: Color::rgb(0x0e7490),
                hover: Color::rgb(0x0b5f75),
                pressed: Color::rgb(0x0e7490),
                ink: Color::rgb(0x0b5f75),
            },
            focus_ring: Color::rgb(0x1a60ef),
        }
    }

    fn neutral_dark() -> Self {
        Self {
            canvas: Color::rgb(0x0a0a0a),
            canvas_alt: Color::rgb(0x0f0f0f),
            surface: Color::rgb(0x171717),
            surface_raised: Color::rgb(0x1c1c1c),
            surface_alt: Color::rgb(0x262626),
            surface_hover: Color::rgb(0x262626),
            surface_pressed: Color::rgb(0x404040),
            sidebar: Color::rgb(0x171717),
            sidebar_hover: Color::rgb(0x262626),
            sidebar_active: Color::rgb(0x262626),
            title_bar: Color::rgb(0x0a0a0a),
            status_bar: Color::rgb(0x0a0a0a),
            field_border: Color::rgb(0x3a3a3a),
            border: Color::rgb(0x262626),
            border_subtle: Color::rgb(0x1f1f1f),
            border_strong: Color::rgb(0x525252),
            text: Color::rgb(0xfafafa),
            text_secondary: Color::rgb(0xd4d4d4),
            text_tertiary: Color::rgb(0xa3a3a3),
            text_disabled: Color::rgb(0x737373),
            accent: Tone {
                base: Color::rgb(0xfafafa),
                hover: Color::rgb(0xe5e5e5),
                pressed: Color::rgb(0xd4d4d4),
                ink: Color::rgb(0xfafafa),
            },
            success: Tone {
                base: Color::rgb(0x22c55e),
                hover: Color::rgb(0x4ade80),
                pressed: Color::rgb(0x16a34a),
                ink: Color::rgb(0x22c55e),
            },
            warning: Tone {
                base: Color::rgb(0xfbbf24),
                hover: Color::rgb(0xfcd34d),
                pressed: Color::rgb(0xe0b90c),
                ink: Color::rgb(0xfbbf24),
            },
            danger: Tone {
                base: Color::rgb(0xff6467),
                hover: Color::rgb(0xff8a8d),
                pressed: Color::rgb(0xef4444),
                ink: Color::rgb(0xff6467),
            },
            info: Tone {
                base: Color::rgb(0x60a5fa),
                hover: Color::rgb(0x93c5fd),
                pressed: Color::rgb(0x60a5fa),
                ink: Color::rgb(0x60a5fa),
            },
            focus_ring: Color::rgb(0x737373),
        }
    }

    fn neutral_light() -> Self {
        Self {
            canvas: Color::rgb(0xfafafa),
            canvas_alt: Color::rgb(0xf5f5f5),
            surface: Color::rgb(0xffffff),
            surface_raised: Color::rgb(0xffffff),
            surface_alt: Color::rgb(0xf5f5f5),
            surface_hover: Color::rgb(0xf5f5f5),
            surface_pressed: Color::rgb(0xe5e5e5),
            sidebar: Color::rgb(0xfafafa),
            sidebar_hover: Color::rgb(0xf5f5f5),
            sidebar_active: Color::rgb(0xe5e5e5),
            title_bar: Color::rgb(0xfafafa),
            status_bar: Color::rgb(0xfafafa),
            field_border: Color::rgb(0xe5e5e5),
            border: Color::rgb(0xe5e5e5),
            border_subtle: Color::rgb(0xf5f5f5),
            border_strong: Color::rgb(0xa3a3a3),
            text: Color::rgb(0x0a0a0a),
            text_secondary: Color::rgb(0x525252),
            text_tertiary: Color::rgb(0x6b6b6b),
            text_disabled: Color::rgb(0xa3a3a3),
            accent: Tone {
                base: Color::rgb(0x171717),
                hover: Color::rgb(0x262626),
                pressed: Color::rgb(0x404040),
                ink: Color::rgb(0x171717),
            },
            success: Tone {
                base: Color::rgb(0x15803d),
                hover: Color::rgb(0x166534),
                pressed: Color::rgb(0x14532d),
                ink: Color::rgb(0x116329),
            },
            warning: Tone {
                base: Color::rgb(0x8a6100),
                hover: Color::rgb(0x755200),
                pressed: Color::rgb(0x604300),
                ink: Color::rgb(0x7a5400),
            },
            danger: Tone {
                base: Color::rgb(0xe7000b),
                hover: Color::rgb(0xc10007),
                pressed: Color::rgb(0xa30006),
                ink: Color::rgb(0xc10007),
            },
            info: Tone {
                base: Color::rgb(0x2563eb),
                hover: Color::rgb(0x1d4ed8),
                pressed: Color::rgb(0x2563eb),
                ink: Color::rgb(0x1a4fbf),
            },
            focus_ring: Color::rgb(0xa3a3a3),
        }
    }

    fn github_dark() -> Self {
        Self {
            canvas: Color::rgb(0x0d1117),
            canvas_alt: Color::rgb(0x010409),
            surface: Color::rgb(0x151b23),
            surface_raised: Color::rgb(0x1c2128),
            surface_alt: Color::rgb(0x010409),
            surface_hover: Color::rgb(0x21262d),
            surface_pressed: Color::rgb(0x30363d),
            sidebar: Color::rgb(0x0d1117),
            sidebar_hover: Color::rgb(0x151b23),
            sidebar_active: Color::rgb(0x1c2b3f),
            title_bar: Color::rgb(0x010409),
            status_bar: Color::rgb(0x010409),
            field_border: Color::rgb(0x3d444d),
            border: Color::rgb(0x30363d),
            border_subtle: Color::rgb(0x21262d),
            border_strong: Color::rgb(0x4d5560),
            text: Color::rgb(0xf0f6fc),
            text_secondary: Color::rgb(0xc9d1d9),
            text_tertiary: Color::rgb(0x9198a1),
            text_disabled: Color::rgb(0x6e7681),
            accent: Tone {
                base: Color::rgb(0x4493f8),
                hover: Color::rgb(0x58a6ff),
                pressed: Color::rgb(0x1f6feb),
                ink: Color::rgb(0x58a6ff),
            },
            success: Tone {
                base: Color::rgb(0x3fb950),
                hover: Color::rgb(0x56d364),
                pressed: Color::rgb(0x2ea043),
                ink: Color::rgb(0x3fb950),
            },
            warning: Tone {
                base: Color::rgb(0xd29922),
                hover: Color::rgb(0xe3b341),
                pressed: Color::rgb(0xbb8009),
                ink: Color::rgb(0xd29922),
            },
            danger: Tone {
                base: Color::rgb(0xf85149),
                hover: Color::rgb(0xff7b72),
                pressed: Color::rgb(0xda3633),
                ink: Color::rgb(0xf85149),
            },
            info: Tone {
                base: Color::rgb(0x58a6ff),
                hover: Color::rgb(0x79c0ff),
                pressed: Color::rgb(0x58a6ff),
                ink: Color::rgb(0x58a6ff),
            },
            focus_ring: Color::rgb(0x4493f8),
        }
    }

    fn github_light() -> Self {
        Self {
            canvas: Color::rgb(0xf6f8fa),
            canvas_alt: Color::rgb(0xeaeef2),
            surface: Color::rgb(0xffffff),
            surface_raised: Color::rgb(0xffffff),
            surface_alt: Color::rgb(0xf6f8fa),
            surface_hover: Color::rgb(0xf6f8fa),
            surface_pressed: Color::rgb(0xeaeef2),
            sidebar: Color::rgb(0xf6f8fa),
            sidebar_hover: Color::rgb(0xeaeef2),
            sidebar_active: Color::rgb(0xe1e7ec),
            title_bar: Color::rgb(0xf6f8fa),
            status_bar: Color::rgb(0xf6f8fa),
            field_border: Color::rgb(0xd1d9e0),
            border: Color::rgb(0xd8dee4),
            border_subtle: Color::rgb(0xeaeef2),
            border_strong: Color::rgb(0xafb8c1),
            text: Color::rgb(0x1f2328),
            text_secondary: Color::rgb(0x59636e),
            text_tertiary: Color::rgb(0x656d76),
            text_disabled: Color::rgb(0x8c959f),
            accent: Tone {
                base: Color::rgb(0x0969da),
                hover: Color::rgb(0x0550ae),
                pressed: Color::rgb(0x033d8b),
                ink: Color::rgb(0x0550ae),
            },
            success: Tone {
                base: Color::rgb(0x1a7f37),
                hover: Color::rgb(0x116329),
                pressed: Color::rgb(0x0a3622),
                ink: Color::rgb(0x116329),
            },
            warning: Tone {
                base: Color::rgb(0x8a6100),
                hover: Color::rgb(0x755200),
                pressed: Color::rgb(0x604300),
                ink: Color::rgb(0x7a5400),
            },
            danger: Tone {
                base: Color::rgb(0xd1242f),
                hover: Color::rgb(0xa40e26),
                pressed: Color::rgb(0x82071e),
                ink: Color::rgb(0xa40e26),
            },
            info: Tone {
                base: Color::rgb(0x0969da),
                hover: Color::rgb(0x0550ae),
                pressed: Color::rgb(0x0969da),
                ink: Color::rgb(0x0550ae),
            },
            focus_ring: Color::rgb(0x0969da),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACES: [&str; 4] = ["canvas", "card", "raised", "inset"];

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

    fn assert_text_contrast(foreground: Color, background: Color, label: &str) {
        let ratio = contrast(foreground, background);
        assert!(
            ratio >= 4.5,
            "{label} contrast was {ratio:.2}:1, below WCAG 4.5:1"
        );
    }

    /// Composite an alpha token over an opaque surface using sRGB channel
    /// interpolation, the same model used by CSS and the renderer.
    fn over(foreground: Color, background: Color) -> Color {
        let (fr, fg, fb, fa) = foreground.channels();
        let (br, bg, bb, _) = background.channels();
        let alpha = f32::from(fa) / 255.0;
        let mix = |front: u8, back: u8| {
            (f32::from(front) * alpha + f32::from(back) * (1.0 - alpha)).round() as u8
        };
        Color::rgba(mix(fr, br), mix(fg, bg), mix(fb, bb), 255)
    }

    fn surfaces(palette: &Palette) -> [Color; 4] {
        [
            palette.canvas,
            palette.surface,
            palette.surface_raised,
            palette.surface_alt,
        ]
    }

    #[test]
    fn every_theme_is_layered() {
        for theme in Theme::ALL {
            let palette = Palette::new(theme);
            assert_eq!(palette.theme, theme);
            assert_eq!(palette.appearance, theme.appearance());
            assert!(palette.surface != palette.canvas);
            if theme.appearance().is_dark() {
                let (_, _, _, alpha) = palette.canvas.channels();
                assert_eq!(alpha, 255);
                assert_ne!(palette.canvas, Color::rgb(0x000000));
            } else {
                assert_ne!(palette.canvas, Color::rgb(0xffffff));
            }
        }
    }

    #[test]
    fn body_secondary_and_muted_text_pass_wcag_aa_on_every_surface() {
        for theme in Theme::ALL {
            let palette = Palette::new(theme);
            for (surface_name, surface) in SURFACES.into_iter().zip(surfaces(&palette)) {
                let name = format!("{}/{surface_name}", theme.label());
                assert_text_contrast(palette.text, surface, &format!("{name} text"));
                assert_text_contrast(
                    palette.text_secondary,
                    surface,
                    &format!("{name} secondary text"),
                );
                assert_text_contrast(
                    palette.text_tertiary,
                    surface,
                    &format!("{name} tertiary text"),
                );
            }
        }
    }

    #[test]
    fn filled_controls_and_semantic_copy_pass_wcag_aa() {
        for theme in Theme::ALL {
            let palette = Palette::new(theme);
            for (surface_name, surface) in [("canvas", palette.canvas), ("card", palette.surface)] {
                for (tone_name, tone) in [
                    ("accent", palette.accent),
                    ("success", palette.success),
                    ("warning", palette.warning),
                    ("danger", palette.danger),
                    ("info", palette.info),
                ] {
                    assert_text_contrast(
                        tone,
                        surface,
                        &format!("{}/{surface_name} {tone_name} text", theme.label()),
                    );
                }
            }
            for (name, on, tone) in [
                ("accent", palette.on_accent, palette.accent),
                ("success", palette.on_success, palette.success),
                ("warning", palette.on_warning, palette.warning),
                ("danger", palette.on_danger, palette.danger),
                ("info", palette.on_info, palette.info),
            ] {
                assert_text_contrast(on, tone, &format!("{} on {name}", theme.label()));
            }
        }
    }

    #[test]
    fn semantic_badge_ink_passes_wcag_on_its_soft_tint() {
        for theme in Theme::ALL {
            let palette = Palette::new(theme);
            for (name, text, soft) in [
                ("accent", palette.accent_text, palette.accent_soft),
                ("success", palette.success_text, palette.success_soft),
                ("warning", palette.warning_text, palette.warning_soft),
                ("danger", palette.danger_text, palette.danger_soft),
                ("info", palette.info_text, palette.info_soft),
            ] {
                let background = over(soft, palette.surface);
                assert_text_contrast(text, background, &format!("{} {name} badge", theme.label()));
            }
        }
    }

    #[test]
    fn selected_row_wash_keeps_titles_and_metadata_legible() {
        for theme in Theme::ALL {
            let palette = Palette::new(theme);
            for (surface_name, surface) in [("canvas", palette.canvas), ("card", palette.surface)] {
                let wash = over(palette.accent_soft, surface);
                let name = format!("{} selected {surface_name} wash", theme.label());
                assert_text_contrast(palette.text, wash, &format!("{name} title"));
                assert_text_contrast(palette.text_secondary, wash, &format!("{name} metadata"));
            }
        }
    }

    #[test]
    fn every_theme_has_a_distinct_accent_identity() {
        for (index, theme) in Theme::ALL.iter().enumerate() {
            for other in &Theme::ALL[index + 1..] {
                assert_ne!(
                    Palette::new(*theme).accent,
                    Palette::new(*other).accent,
                    "{} and {} share an accent",
                    theme.label(),
                    other.label()
                );
            }
        }
    }

    #[test]
    fn theme_metadata_is_complete_and_unique() {
        assert_eq!(Theme::default(), Theme::NeutralDark);
        assert_eq!(Theme::ALL.len(), 6);
        assert_eq!(
            Theme::ALL
                .iter()
                .filter(|theme| theme.appearance() == Appearance::Dark)
                .count(),
            3
        );
        assert_eq!(
            Theme::ALL
                .iter()
                .filter(|theme| theme.appearance() == Appearance::Light)
                .count(),
            3
        );
        for (index, theme) in Theme::ALL.iter().enumerate() {
            assert_eq!(theme.palette().theme, *theme);
            for other in &Theme::ALL[index + 1..] {
                assert_ne!(theme.label(), other.label());
            }
        }
    }
}
