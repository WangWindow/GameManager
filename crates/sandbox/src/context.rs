//! Per-launch profile data independent of the library store.

use std::path::PathBuf;

/// Everything a runner needs to isolate one game profile.
#[derive(Clone, Debug)]
pub struct LaunchContext {
    pub profile: PathBuf,
    pub root: PathBuf,
    pub record_logs: bool,
    /// Selected Wine prefix for a UMU launch.
    pub wine_prefix: PathBuf,
}

impl LaunchContext {
    pub fn new(root: PathBuf, profile: PathBuf, record_logs: bool) -> Self {
        let wine_prefix = root.join("runtimes/umu/wine");
        Self {
            profile,
            root,
            record_logs,
            wine_prefix,
        }
    }

    /// Selects a managed Wine prefix instead of the default.
    pub fn with_wine_prefix(mut self, wine_prefix: PathBuf) -> Self {
        self.wine_prefix = wine_prefix;
        self
    }

    /// The profile HOME shared by native and NW.js processes.
    pub fn home(&self) -> PathBuf {
        self.profile.join("home")
    }

    /// Dedicated temporary directory; also used by NW.js socket checks.
    pub fn temporary(&self) -> PathBuf {
        self.profile.join("tmp")
    }

    /// Shared or per-profile runtime component root.
    pub fn runtime(&self, component: &str) -> PathBuf {
        self.root.join("runtimes").join(component)
    }

    /// Log file destination for runner output.
    pub fn log(&self) -> PathBuf {
        self.profile.join("launch.log")
    }
}

/// Startup result, not a running-process monitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// A directly launched native or NW.js process started.
    Started,
    /// A wrapper started; this is not proof that its eventual game is running.
    HandedOff,
}
