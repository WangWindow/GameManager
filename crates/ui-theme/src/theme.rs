//! The available color themes and their light or dark appearance.

use crate::Palette;

/// A color theme, independent of the active widget style.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Theme {
    /// Catppuccin's dark flavor: deep blue-grey surfaces and pastel tones.
    CatppuccinMocha,
    /// Catppuccin's light flavor: soft blue-grey surfaces and pastel tones.
    CatppuccinLatte,
    /// The default shadcn neutral dark palette.
    #[default]
    NeutralDark,
    /// The shadcn neutral light palette.
    NeutralLight,
    /// GitHub's Primer dark palette.
    GitHubDark,
    /// GitHub's Primer light palette.
    GitHubLight,
}

impl Theme {
    /// Every theme, with the neutral defaults first.
    pub const ALL: [Self; 6] = [
        Self::NeutralDark,
        Self::NeutralLight,
        Self::CatppuccinMocha,
        Self::CatppuccinLatte,
        Self::GitHubDark,
        Self::GitHubLight,
    ];

    /// The human-readable name shown in settings.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::NeutralDark => "Neutral Dark",
            Self::NeutralLight => "Neutral Light",
            Self::GitHubDark => "GitHub Dark",
            Self::GitHubLight => "GitHub Light",
        }
    }

    /// Whether this theme renders light or dark controls.
    #[must_use]
    pub const fn appearance(self) -> Appearance {
        match self {
            Self::CatppuccinMocha | Self::NeutralDark | Self::GitHubDark => Appearance::Dark,
            Self::CatppuccinLatte | Self::NeutralLight | Self::GitHubLight => Appearance::Light,
        }
    }

    /// Resolve the semantic colors for this theme.
    #[must_use]
    pub fn palette(self) -> Palette {
        Palette::new(self)
    }
}

/// The active color mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

impl Appearance {
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}
