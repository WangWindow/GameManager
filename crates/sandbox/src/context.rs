//! Per-launch profile data independent of the library store.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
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
    ///
    /// Profile names are UUIDs, which makes a path below the data root too
    /// long for Chromium's Unix socket. A short runtime path keeps the socket
    /// valid while still separating games.
    pub fn temporary(&self) -> PathBuf {
        let mut hash = DefaultHasher::new();
        self.profile.hash(&mut hash);
        let short = hash.finish() & 0xffff_ffff_ffff;
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join(format!("gamemanager-{short:012x}"))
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
