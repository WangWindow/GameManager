//! Application API: owned view models plus the message/context boundary.

#![forbid(unsafe_code)]

mod context;
mod error;
mod launch;
mod message;
mod model;

pub use context::Context;
pub use error::ApiError;
pub use gamemanager_config::{
    DEFAULT_CARD_WIDTH, Level, MAX_CARD_WIDTH, MAX_DEPTH, MAX_EXCLUSIONS, MIN_CARD_WIDTH,
    Preferences,
};
pub use gamemanager_core::{
    Component, LaunchTarget, OperationProgress, RunnerKind, validate_wine_prefix_id,
};
pub use launch::{LaunchError, LaunchExit, LaunchExitCallback, LaunchOutcome, LaunchReport};
pub use message::{Event, Message};
pub use model::{
    ComponentAction, ComponentSummary, Game, GameDraft, GameSummary, LibrarySort, ProfileSummary,
    PythonSummary, ScanCandidate, ScanEntry, ScanOptions, ScanRequest, ScanSelection, Snapshot,
    WinePrefixSummary, WineSummary,
};
