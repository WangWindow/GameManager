//! Scan candidates and title/grouping helpers.

use std::path::{Path, PathBuf};

use gamemanager_core::LaunchTarget;

/// Alternate launch targets believed to belong to the same game.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub title: String,
    /// Working directory shared by this candidate's alternative inputs.
    pub root: PathBuf,
    /// Recommended entry first; users may select any alternative before import.
    pub entries: Vec<LaunchTarget>,
}

/// Suggested title; manifests and index pages use their containing directory.
pub fn title_for(path: &Path) -> String {
    let path = if path
        .file_name()
        .is_some_and(|n| n == "package.json" || n == "index.html")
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

pub(super) fn normalized_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .replace([' ', '_', '-'], "")
}

pub(super) fn is_collection(name: &str) -> bool {
    matches!(
        name.to_lowercase().as_str(),
        "games" | "library" | "downloads" | "collection"
    )
}
