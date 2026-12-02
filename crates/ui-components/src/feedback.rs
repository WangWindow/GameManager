//! In-place status, loading indicators, empty states, and transient feedback.

use gamemanager_ui_kit::backend::{ElementId, SharedString, Styled as _};
use gamemanager_ui_theme::Color;

pub use gamemanager_ui_kit::backend::component::alert::{Alert, AlertVariant};
pub use gamemanager_ui_kit::backend::component::empty::{
    Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
pub use gamemanager_ui_kit::backend::component::notification::{
    Notification as Toast, NotificationType,
};
pub use gamemanager_ui_kit::backend::component::progress::{Progress, ProgressCircle};
pub use gamemanager_ui_kit::backend::component::skeleton::Skeleton;
pub use gamemanager_ui_kit::backend::component::spinner::Spinner;

use crate::theme::{ColorExt as _, UiTheme};

/// Builds a toast whose surface and border carry the semantic color of its
/// kind while the message keeps the theme's normal text color.
///
/// The tint is mixed into the raised surface instead of using a translucent
/// wash, so a toast stays legible over any page or dialog behind it. Colors
/// come from the active project palette, not hardcoded values.
#[must_use]
pub fn toast(kind: NotificationType, theme: &UiTheme, message: impl Into<SharedString>) -> Toast {
    let (base, tint) = toast_colors(kind, theme);
    Toast::new()
        .message(message)
        .with_type(kind)
        .bg(base.hsla())
        .border_color(tint.hsla())
}

fn toast_colors(kind: NotificationType, theme: &UiTheme) -> (Color, Color) {
    let tone = match kind {
        NotificationType::Info => theme.color.info,
        NotificationType::Success => theme.color.success,
        NotificationType::Warning => theme.color.warning,
        NotificationType::Error => theme.color.danger,
    };
    (
        mix(theme.color.surface_raised, tone, 0.12),
        mix(theme.color.surface_raised, tone, 0.5),
    )
}

/// Mixes two opaque colors in sRGB. `amount` is clamped to 0.0–1.0 and the
/// result is always opaque so the toast never shows the page through it.
fn mix(base: Color, tone: Color, amount: f32) -> Color {
    let amount = amount.clamp(0.0, 1.0);
    let (br, bg, bb, _) = base.channels();
    let (tr, tg, tb, _) = tone.channels();
    let channel = |from: u8, to: u8| {
        (f32::from(from) + (f32::from(to) - f32::from(from)) * amount).round() as u8
    };
    Color::rgb(
        (u32::from(channel(br, tr)) << 16)
            | (u32::from(channel(bg, tg)) << 8)
            | u32::from(channel(bb, tb)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palettes::Theme;
    use crate::style::Style;

    #[test]
    fn toast_tones_are_distinct_and_opaque_in_every_palette() {
        for theme in Theme::ALL {
            let ui = UiTheme::new(Style::Base, theme);
            let kinds = [
                NotificationType::Info,
                NotificationType::Success,
                NotificationType::Warning,
                NotificationType::Error,
            ];
            let mut backgrounds = Vec::new();
            for kind in kinds {
                let (background, border) = toast_colors(kind, &ui);
                assert_eq!(background.channels().3, 0xFF);
                assert_eq!(border.channels().3, 0xFF);
                assert_ne!(background, ui.color.surface_raised);
                assert_ne!(border, ui.color.border);
                backgrounds.push(background);
            }
            for (index, color) in backgrounds.iter().enumerate() {
                assert!(
                    !backgrounds[index + 1..].contains(color),
                    "{} toast tones shared a background",
                    theme.label()
                );
            }
        }
    }

    #[test]
    fn mix_is_opaque_and_clamps_the_amount() {
        let base = Color::rgb(0x101010);
        let tone = Color::rgb(0xffffff);
        assert_eq!(mix(base, tone, 0.0), base);
        assert_eq!(mix(base, tone, 1.0), tone);
        assert_eq!(mix(base, tone, 2.0), tone);
    }
}

/// A measurable portion of work, or a stage with an unknown total.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProgressState {
    Indeterminate,
    /// Completion as a fraction from 0.0 to 1.0.
    Fraction(f32),
}

impl ProgressState {
    /// Converts finite fractions to the toolkit's 0–100 scale.
    #[must_use]
    pub fn percent(self) -> Option<f32> {
        match self {
            Self::Fraction(value) if value.is_finite() => Some(value.clamp(0.0, 1.0) * 100.0),
            _ => None,
        }
    }
}

/// A labeled progress bar that respects the platform's reduced motion setting.
#[must_use]
pub fn progress(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    state: ProgressState,
) -> Progress {
    let percent = state.percent();
    Progress::new(id)
        .accessibility_label(label)
        .value(percent.unwrap_or_default())
        .loading(percent.is_none())
}
