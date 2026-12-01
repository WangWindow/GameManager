//! Per-game HOME/XDG/temp environment.

use std::fs::{self, OpenOptions};
use std::io;
use std::process::{Command, Stdio};

use crate::LaunchContext;

/// Applies isolated data locations. This is data isolation, not a filesystem sandbox.
///
/// # Errors
///
/// Returns an error when profile directories or the log file cannot be created.
pub fn apply(command: &mut Command, context: &LaunchContext) -> io::Result<()> {
    let home = context.home();
    let temporary = context.temporary();
    fs::create_dir_all(&home)?;
    fs::create_dir_all(&temporary)?;
    for (key, directory) in [
        ("HOME", home.clone()),
        ("XDG_DATA_HOME", home.join(".local/share")),
        ("HOST_XDG_DATA_HOME", home.join(".local/share")),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_CACHE_HOME", home.join(".cache")),
        ("XDG_STATE_HOME", home.join(".local/state")),
        ("TMPDIR", temporary),
        ("DXVK_STATE_CACHE_PATH", context.profile.join("cache/dxvk")),
        ("PROTON_LOG_DIR", context.profile.join("logs")),
        ("PROTON_CRASH_REPORT_DIR", context.profile.join("crashes")),
    ] {
        command.env(key, directory);
    }
    command.stdin(Stdio::null());
    Ok(())
}

/// Routes child output to the profile log or discards it.
///
/// # Errors
///
/// Returns an error when the log file cannot be opened.
pub fn route_output(command: &mut Command, context: &LaunchContext) -> io::Result<()> {
    if context.record_logs {
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(context.log())?;
        command.stdout(log.try_clone()?).stderr(log);
    } else {
        command.stdout(Stdio::null()).stderr(Stdio::null());
    }
    Ok(())
}
