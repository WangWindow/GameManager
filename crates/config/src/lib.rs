//! Durable application configuration: paths, preferences, scan defaults, and
//! pinned runtime definitions.

#![forbid(unsafe_code)]

mod components;
mod paths;
mod preferences;
mod scan;

pub use components::{DEFINITIONS, python_path};
pub use gamemanager_log::Level;
pub use paths::{LIBRARY_FILE, Paths};
pub use preferences::{DesignSystem, LibrarySort, LibraryView, Preferences, ThemePreference};
pub use scan::{MAX_DEPTH, ScanOptions};
