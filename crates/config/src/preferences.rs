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

/// Library presentation chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibraryView {
    /// Artwork cards laid out in a grid.
    #[default]
    Cards,
    /// Compact rows of text.
    List,
}

/// Interface language chosen by the user.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// Follow the desktop's preferred languages.
    #[default]
    System,
    /// English.
    English,
    /// Simplified Chinese.
    Chinese,
}

/// Durable application settings, including defaults for new scans.
///
/// Older preference files from the previous UI toolkit still contain `theme`,
/// `style`, `view`, and `compact_grid`, and earlier builds wrote `card_width`.
/// Those keys are ignored rather than failing the whole document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Append runner output and launch diagnostics to the game's profile.
    pub record_logs: bool,
    /// New scans start from these values.
    pub scan: ScanOptions,
    /// Library ordering. Filtering is session-local.
    pub sort: LibrarySort,
    /// Library presentation: artwork cards or compact rows.
    pub library_view: LibraryView,
    /// Interface language; `System` follows the desktop's preference.
    pub language: Language,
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
            library_view: LibraryView::Cards,
            language: Language::System,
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
        assert_eq!(preferences.library_view, LibraryView::Cards);
        assert_eq!(preferences.language, Language::System);
        assert!(preferences.custom_title_bar);
    }

    #[test]
    fn older_documents_read_with_defaults() {
        let preferences: Preferences = toml::from_str("record_logs = false\n").unwrap();
        assert_eq!(preferences.scan.depth, 4);
        assert_eq!(preferences.log_level, Level::Info);
        assert_eq!(preferences.library_view, LibraryView::Cards);
        assert_eq!(preferences.language, Language::System);
        assert!(preferences.custom_title_bar);
    }

    #[test]
    fn legacy_ui_preferences_are_ignored() {
        let preferences: Preferences = toml::from_str(
            "theme = 'github-dark'\nstyle = 'fluent'\nview = 'list'\ncompact_grid = true\ncard_width = 288\n",
        )
        .unwrap();
        assert_eq!(preferences, Preferences::default());
        assert_eq!(preferences.library_view, LibraryView::Cards);
    }

    #[test]
    fn library_view_keys_decode_from_snake_case() {
        let cards: Preferences = toml::from_str("library_view = 'cards'\n").unwrap();
        assert_eq!(cards.library_view, LibraryView::Cards);
        let list: Preferences = toml::from_str("library_view = 'list'\n").unwrap();
        assert_eq!(list.library_view, LibraryView::List);
    }

    #[test]
    fn language_keys_decode_from_snake_case() {
        let system: Preferences = toml::from_str("language = 'system'\n").unwrap();
        assert_eq!(system.language, Language::System);
        let english: Preferences = toml::from_str("language = 'english'\n").unwrap();
        assert_eq!(english.language, Language::English);
        let chinese: Preferences = toml::from_str("language = 'chinese'\n").unwrap();
        assert_eq!(chinese.language, Language::Chinese);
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
            library_view: LibraryView::List,
            language: Language::Chinese,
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
        let value: toml::Value = toml::from_str(&text).unwrap();
        let table = value.as_table().unwrap();
        for legacy in ["theme", "style", "view", "compact_grid", "card_width"] {
            assert!(
                !table.contains_key(legacy),
                "legacy key {legacy} was written"
            );
        }
        assert_eq!(
            table.get("library_view").and_then(toml::Value::as_str),
            Some("cards")
        );
        assert_eq!(
            table.get("language").and_then(toml::Value::as_str),
            Some("system")
        );
    }
}
