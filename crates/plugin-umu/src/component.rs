//! UMU component inspection, installation, and launcher-only removal.

use std::fs;
use std::io;
use std::path::Path;

use gamemanager_core::{Component, OperationProgress};
use gamemanager_plugin_python::ready as python_ready;
use gamemanager_plugin_utils::{
    InstallMode, plain_directory, plain_file, read_version, remove_path, require_installed,
};

/// Reads the one installed version without network access.
///
/// UMU is ready only when both the launcher and its managed interpreter exist.
///
/// # Errors
///
/// Returns an error when an existing version marker cannot be read.
pub fn installed(root: &Path) -> io::Result<Option<String>> {
    let directory = Component::Umu.directory(root);
    let ready = plain_file(&directory.join("umu-run")) && python_ready(root);
    if !plain_directory(&directory) || !ready {
        return Ok(None);
    }
    read_version(&directory)
}

/// Installs or repairs the pinned UMU launcher and its Python dependency.
///
/// The caller must hold the shared component lock; the Python dependency is
/// ensured under that same lock rather than acquiring it again.
///
/// # Errors
///
/// Returns installation errors or a cleanup error after a new runtime has
/// already been published.
pub fn install(
    root: &Path,
    parent: &Path,
    mode: InstallMode,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    crate::runtime::install(root, parent, mode, progress)
}

/// Removes only UMU-owned launcher files. The default Wine prefix and any
/// backup directory are deliberately preserved.
///
/// The caller must hold the shared component lock.
///
/// # Errors
///
/// Returns an error if a launcher entry cannot be removed.
pub fn remove(root: &Path) -> io::Result<()> {
    let directory = Component::Umu.directory(root);
    remove_launcher(&directory)
}

fn remove_launcher(directory: &Path) -> io::Result<()> {
    const LAUNCHER_ENTRIES: [&str; 3] = ["umu-run", "version", "runtime"];
    if !plain_directory(directory) {
        // A symlink or file is removed without following it into its target.
        return remove_path(directory);
    }
    for entry in LAUNCHER_ENTRIES {
        remove_path(&directory.join(entry))?;
    }
    match fs::remove_dir(directory) {
        Ok(()) => Ok(()),
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
            ) =>
        {
            Ok(())
        }
        Err(error) => Err(error),
    }
}

/// Fails early when UMU or its managed interpreter is unavailable.
///
/// # Errors
///
/// Returns a not-found error with installation guidance when UMU is absent.
pub fn require(root: &Path) -> io::Result<()> {
    require_installed(
        Component::Umu.label(),
        Component::Umu.key(),
        installed(root)?.is_some(),
    )
}
