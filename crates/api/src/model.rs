//! Owned data transferred between the application core and presentation.

use std::path::PathBuf;

use gamemanager_config::Preferences;
use gamemanager_core::{Component, LaunchTarget, RunnerKind};

pub use gamemanager_config::{LibrarySort, LibraryView, ScanOptions, ThemePreference};
pub use gamemanager_core::Game;

/// A library row prepared for display and editing.
#[derive(Clone, Debug)]
pub struct GameSummary {
    pub id: u64,
    pub title: String,
    pub root: PathBuf,
    pub entry: PathBuf,
    pub runner: RunnerKind,
    /// Present for External targets only.
    pub command: Option<PathBuf>,
    pub arguments: Vec<String>,
    pub cover: Option<PathBuf>,
    /// Existing image selected by the cover field or automatic discovery.
    pub cover_image: Option<PathBuf>,
    pub profile: PathBuf,
    pub needs_setup: bool,
    /// Selected Wine prefix, or the default when omitted.
    pub wine_prefix: Option<String>,
}

impl GameSummary {
    /// Suggested title from an entry path; manifests and index pages use their
    /// containing directory.
    pub fn title_for(path: &std::path::Path) -> String {
        let path = if path
            .file_name()
            .is_some_and(|name| name == "package.json" || name == "index.html")
        {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        path.file_stem()
            .or_else(|| path.file_name())
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

/// Status of the original default Wine prefix.
#[derive(Clone, Debug)]
pub struct WineSummary {
    pub directory: PathBuf,
    pub ready: bool,
}

/// A named Wine prefix managed by UMU.
#[derive(Clone, Debug)]
pub struct WinePrefixSummary {
    pub id: String,
    pub directory: PathBuf,
    pub ready: bool,
}

/// Status and pinned versions of the Python installation that UMU uses.
#[derive(Clone, Debug)]
pub struct PythonSummary {
    pub directory: PathBuf,
    pub interpreter: PathBuf,
    pub version: String,
    /// Version of the uv installer, not a separately installed tool.
    pub uv_version: String,
    pub ready: bool,
}

/// Application state resolved by the service for presentation.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub games: Vec<GameSummary>,
    pub components: Vec<ComponentSummary>,
    /// Original default prefix for existing games.
    pub wine: WineSummary,
    /// Named prefixes available for assignment to UMU games.
    pub wine_list: Vec<WinePrefixSummary>,
    pub python: PythonSummary,
    pub preferences: Preferences,
    pub data_root: PathBuf,
    pub log_path: PathBuf,
}

/// One active or unused profile in the unified profile view.
#[derive(Clone, Debug)]
pub struct ProfileSummary {
    /// Stable game ID, whether or not the game still exists.
    pub id: u64,
    /// Expected numeric profile path under the application data root.
    pub directory: PathBuf,
    /// Active game title, or `None` for an unused profile.
    pub game_title: Option<String>,
    /// Sum of apparent file sizes, collected only by an explicit profile listing.
    /// `None` when the profile is uncreated, unsafe, or cannot be read.
    pub bytes: Option<u64>,
    /// True only for a plain profile directory; absent or unsafe active profiles
    /// remain listed but are never opened or deleted.
    pub exists: bool,
}

/// Shared-component status, including a non-fatal read error.
#[derive(Clone, Debug)]
pub struct ComponentSummary {
    pub component: Component,
    pub version: Option<String>,
    pub error: Option<String>,
    pub directory: PathBuf,
}

/// User-editable game fields before validation.
#[derive(Clone, Debug)]
pub struct GameDraft {
    pub title: String,
    pub root: Option<PathBuf>,
    pub entry: PathBuf,
    pub runner: RunnerKind,
    /// False lets the application infer the runner from the entry.
    pub explicit_runner: bool,
    pub command: Option<PathBuf>,
    pub arguments: Vec<String>,
    pub cover: Option<PathBuf>,
    /// `None` selects the default prefix for an UMU game.
    pub wine_prefix: Option<String>,
}

/// One requested scan, including saved or session-edited options.
#[derive(Clone, Debug)]
pub struct ScanRequest {
    pub directory: PathBuf,
    pub options: ScanOptions,
}

/// A candidate game and its alternative runners before import.
#[derive(Clone, Debug)]
pub struct ScanCandidate {
    pub title: String,
    pub root: PathBuf,
    pub entries: Vec<ScanEntry>,
    pub duplicate: bool,
}

/// One selectable entry belonging to a candidate.
#[derive(Clone, Debug)]
pub struct ScanEntry {
    pub runner: RunnerKind,
    pub path: PathBuf,
    /// The validated domain target, passed back on import.
    pub target: LaunchTarget,
}

/// A candidate with the chosen alternative entry.
#[derive(Clone, Debug)]
pub struct ScanSelection {
    pub candidate: ScanCandidate,
    pub entry: usize,
}

/// Explicit shared-component operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComponentAction {
    Install,
    Update,
    Remove,
}

/// Startup result exposed to presentation as a small value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    Started,
    HandedOff,
}

/// Final status of a launched process, reported after the launch returns.
///
/// For a handoff this describes the launcher process, not necessarily the game
/// it eventually starts. The transition callback may run on a background
/// thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchExit {
    pub success: bool,
    pub status: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_use_the_containing_directory_for_manifest_and_index_pages() {
        assert_eq!(
            GameSummary::title_for(std::path::Path::new("/games/Adventure/package.json")),
            "Adventure"
        );
        assert_eq!(
            GameSummary::title_for(std::path::Path::new("/games/Adventure/index.html")),
            "Adventure"
        );
        assert_eq!(
            GameSummary::title_for(std::path::Path::new("/games/Adventure/launch.sh")),
            "launch"
        );
    }

    #[test]
    fn api_errors_display_without_leaking_service_types() {
        let error = crate::ApiError::from(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing entry",
        ));
        assert_eq!(error.to_string(), "missing entry");
        assert_eq!(error.message, "missing entry");
    }
}
