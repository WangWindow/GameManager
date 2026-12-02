//! Application API: owned view models plus the message/context boundary.

#![forbid(unsafe_code)]

mod context;
mod error;
mod message;
mod model;

pub use context::Context;
pub use error::ApiError;
pub use gamemanager_config::{DesignSystem, Level, MAX_DEPTH, MAX_EXCLUSIONS, Preferences};
pub use gamemanager_core::{
    Component, LaunchTarget, OperationProgress, RunnerKind, validate_wine_prefix_id,
};
pub use message::{Event, Message};
pub use model::{
    ComponentAction, ComponentSummary, Game, GameDraft, GameSummary, LaunchExit, LaunchOutcome,
    LibrarySort, LibraryView, ProfileSummary, PythonSummary, ScanCandidate, ScanEntry, ScanOptions,
    ScanRequest, ScanSelection, Snapshot, ThemePreference, WinePrefixSummary, WineSummary,
};
