//! Application preferences independent of individual game profiles.

use gamemanager_log::Level;
use serde::{Deserialize, Serialize};

use crate::scan::ScanOptions;

/// Library ordering chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySort {
    #[default]
    Title,
    Added,
    Runner,
}

/// Size of the artwork cards in the library grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CardSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Small => "Small",
            Self::Medium => "Medium",
            Self::Large => "Large",
        }
    }
}

/// Durable application settings, including defaults for new scans.
///
/// Older preference files from the previous UI toolkit still contain `theme`,
/// `style`, `view`, and `compact_grid`. Those keys are ignored rather than
/// failing the whole document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Append runner output and launch diagnostics to the game's profile.
    pub record_logs: bool,
    /// New scans start from these values.
    pub scan: ScanOptions,
    /// Library ordering. Filtering is session-local.
    pub sort: LibrarySort,
    /// Artwork card size in the library grid.
    pub card_size: CardSize,
    /// Diagnostic log verbosity.
    pub log_level: Level,
    /// Draw the window title bar and controls in the application.
    pub custom_title_bar: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            record_logs: true,
            scan: ScanOptions::default(),
            sort: LibrarySort::Title,
            card_size: CardSize::Medium,
            log_level: Level::Info,
            custom_title_bar: true,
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
        assert_eq!(preferences.log_level, Level::Info);
        assert_eq!(preferences.card_size, CardSize::Medium);
        assert!(preferences.custom_title_bar);
    }

    #[test]
    fn older_documents_read_with_defaults() {
        let preferences: Preferences = toml::from_str("record_logs = false\n").unwrap();
        assert_eq!(preferences.scan.depth, 4);
        assert_eq!(preferences.log_level, Level::Info);
        assert_eq!(preferences.card_size, CardSize::Medium);
        assert!(preferences.custom_title_bar);
    }

    #[test]
    fn legacy_ui_preferences_are_ignored() {
        let preferences: Preferences = toml::from_str(
            "theme = 'github-dark'\nstyle = 'fluent'\nview = 'list'\ncompact_grid = true\n",
        )
        .unwrap();
        assert_eq!(preferences, Preferences::default());
    }
}

#[cfg(test)]
mod serialization_tests {
    use super::*;

    #[test]
    fn every_field_round_trips_through_toml() {
        let preferences = Preferences {
            record_logs: false,
            scan: ScanOptions {
                depth: 3,
                exclude: vec!["skip/".into()],
                preferred: gamemanager_core::RunnerKind::Nwjs,
            },
            sort: LibrarySort::Added,
            card_size: CardSize::Large,
            log_level: Level::Trace,
            custom_title_bar: false,
        };
        let text = toml::to_string(&preferences).unwrap();
        let decoded: Preferences = toml::from_str(&text).unwrap();
        assert_eq!(decoded, preferences);
    }

    #[test]
    fn legacy_ui_keys_are_not_written_again() {
        let text = toml::to_string(&Preferences::default()).unwrap();
        assert!(!text.contains("theme"));
        assert!(!text.contains("style"));
        assert!(!text.contains("view"));
        assert!(!text.contains("compact_grid"));
    }
}
