//! Application preferences independent of individual game profiles.

use gamemanager_log::Level;
use serde::{Deserialize, Serialize};

use crate::scan::ScanOptions;

/// The selected color palette, independent of widget styling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    CatppuccinMocha,
    #[serde(alias = "catppuccin-lattle")]
    CatppuccinLatte,
    #[default]
    #[serde(alias = "dark", alias = "system")]
    NeutralDark,
    #[serde(alias = "light")]
    NeutralLight,
    #[serde(rename = "github-dark")]
    GitHubDark,
    #[serde(rename = "github-light")]
    GitHubLight,
}

impl ThemePreference {
    pub const ALL: [Self; 6] = [
        Self::NeutralDark,
        Self::NeutralLight,
        Self::CatppuccinMocha,
        Self::CatppuccinLatte,
        Self::GitHubDark,
        Self::GitHubLight,
    ];
}

/// Application-wide widget styling, independent of the current color mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DesignSystem {
    #[default]
    #[serde(rename = "shadcn_base", alias = "base")]
    Base,
    Fluent,
    #[serde(rename = "github")]
    GitHub,
}

impl DesignSystem {
    pub const ALL: [Self; 3] = [Self::Base, Self::Fluent, Self::GitHub];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Base => "Base",
            Self::Fluent => "Fluent",
            Self::GitHub => "GitHub",
        }
    }
}

/// Library presentation chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryView {
    #[default]
    Cards,
    List,
}

/// Library ordering chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySort {
    #[default]
    Title,
    Added,
    Runner,
}

/// Durable application settings, including defaults for new scans.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub theme: ThemePreference,
    #[serde(alias = "design_system")]
    pub style: DesignSystem,
    /// Append runner stdout/stderr to the game's profile rather than discarding it.
    pub record_logs: bool,
    /// New scans start from these values.
    pub scan: ScanOptions,
    /// Card or list presentation for the library.
    pub view: LibraryView,
    /// Use smaller library covers in card view.
    pub compact_grid: bool,
    /// Library ordering. Filtering is session-local.
    pub sort: LibrarySort,
    /// Diagnostic log verbosity.
    pub log_level: Level,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::default(),
            style: DesignSystem::default(),
            record_logs: true,
            scan: ScanOptions::default(),
            view: LibraryView::Cards,
            compact_grid: false,
            sort: LibrarySort::Title,
            log_level: Level::Info,
        }
    }
}

impl Preferences {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_include_the_shipped_scan_scheme() {
        let preferences = Preferences::default();
        assert_eq!(preferences.scan.depth, 4);
        assert!(!preferences.scan.exclude.is_empty());
        assert!(!preferences.compact_grid);
        assert_eq!(preferences.view, LibraryView::Cards);
        assert_eq!(preferences.log_level, Level::Info);
    }

    #[test]
    fn older_documents_read_with_defaults() {
        let preferences: Preferences =
            toml::from_str("theme = \"dark\"\nrecord_logs = false\n").unwrap();
        assert_eq!(preferences.theme, ThemePreference::NeutralDark);
        assert_eq!(preferences.style, DesignSystem::Base);
        assert_eq!(preferences.scan.depth, 4);
        assert_eq!(preferences.log_level, Level::Info);
    }

    #[test]
    fn saved_legacy_style_and_light_mode_are_preserved() {
        let preferences: Preferences =
            toml::from_str("theme = 'light'\ndesign_system = 'fluent'\n").unwrap();
        assert_eq!(preferences.theme, ThemePreference::NeutralLight);
        assert_eq!(preferences.style, DesignSystem::Fluent);
    }
}

#[cfg(test)]
mod serialization_tests {
    use super::*;

    #[test]
    fn every_field_round_trips_through_toml() {
        let preferences = Preferences {
            theme: ThemePreference::CatppuccinLatte,
            style: DesignSystem::GitHub,
            record_logs: false,
            scan: ScanOptions {
                depth: 3,
                exclude: vec!["skip/".into()],
                preferred: gamemanager_core::RunnerKind::Nwjs,
            },
            view: LibraryView::List,
            compact_grid: true,
            sort: LibrarySort::Added,
            log_level: Level::Trace,
        };
        let text = toml::to_string(&preferences).unwrap();
        let decoded: Preferences = toml::from_str(&text).unwrap();
        assert_eq!(decoded, preferences);
    }

    #[test]
    fn unknown_preference_fields_are_rejected() {
        let error = toml::from_str::<Preferences>("unknown = true").unwrap_err();
        assert!(error.to_string().contains("unknown field"), "{error}");
    }

    #[test]
    fn base_style_keeps_the_legacy_key_and_accepts_the_readable_alias() {
        let preferences = Preferences {
            style: DesignSystem::Base,
            ..Preferences::default()
        };
        let text = toml::to_string(&preferences).unwrap();
        assert!(text.contains("style = \"shadcn_base\""), "{text}");

        let legacy: Preferences = toml::from_str("style = \"shadcn_base\"").unwrap();
        let alias: Preferences = toml::from_str("style = \"base\"").unwrap();
        assert_eq!(legacy.style, DesignSystem::Base);
        assert_eq!(alias.style, DesignSystem::Base);
    }

    #[test]
    fn every_palette_has_a_stable_key_and_can_use_any_control_style() {
        for (theme, key) in ThemePreference::ALL.into_iter().zip([
            "neutral-dark",
            "neutral-light",
            "catppuccin-mocha",
            "catppuccin-latte",
            "github-dark",
            "github-light",
        ]) {
            for style in DesignSystem::ALL {
                let preferences = Preferences {
                    theme,
                    style,
                    ..Preferences::default()
                };
                let text = toml::to_string(&preferences).unwrap();
                let parsed: toml::Value = toml::from_str(&text).unwrap();
                assert_eq!(parsed["theme"].as_str(), Some(key));
                assert_eq!(toml::from_str::<Preferences>(&text).unwrap(), preferences);
            }
        }
    }
}
