//! Typed results and recovery information for game launches.

use std::fmt;
use std::path::PathBuf;

use crate::ApiError;

/// The result of observing startup, not proof that a game window opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// The directly started process was still running at the end of observation.
    Started,
    /// A launcher was still running; the eventual game was not observed.
    HandedOff,
    /// The observed process exited successfully during startup.
    Exited { status: String },
    /// The process was spawned, but its startup status could not be observed.
    Unconfirmed,
}

/// Identifies the attempted game and its initial process observation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchReport {
    pub title: String,
    pub outcome: LaunchOutcome,
    /// A recorded launch log, when available.
    pub log: Option<PathBuf>,
}

/// Final status of the process GameManager started, not its detached children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchExit {
    pub success: bool,
    pub status: String,
}

/// Receives the final observed status or a wait error.
pub type LaunchExitCallback = Box<dyn FnOnce(Result<LaunchExit, ApiError>) + Send>;

/// A launch failure with recovery information for the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchError {
    pub message: String,
    /// The configured entry to relocate, when it no longer exists.
    pub missing_entry: Option<PathBuf>,
    /// A recorded launch log, when available.
    pub log: Option<PathBuf>,
}

impl From<ApiError> for LaunchError {
    fn from(error: ApiError) -> Self {
        Self {
            message: error.message,
            missing_entry: None,
            log: None,
        }
    }
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LaunchError {}
