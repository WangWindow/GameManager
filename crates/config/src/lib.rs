//! Durable application configuration: paths, preferences, scan defaults, and
//! pinned runtime definitions.

#![forbid(unsafe_code)]

mod components;
mod covers;
mod paths;
mod preferences;
mod scan;

pub use components::{DEFINITIONS, python_path};
pub use covers::{
    CoverRules, cover_rules, discover_cover, package_icon, resolve_cover, supported_cover,
};
pub use gamemanager_log::Level;
pub use paths::{DATABASE_FILE, LEGACY_LIBRARY_FILE, Paths};
pub use preferences::{Language, LibrarySort, LibraryView, Preferences};
pub use scan::{MAX_DEPTH, MAX_EXCLUSIONS, ScanOptions};
