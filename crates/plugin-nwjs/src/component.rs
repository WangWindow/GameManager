//! NW.js component inspection, recovery, installation, and removal.

use std::io;
use std::path::Path;

use gamemanager_core::{Component, OperationProgress};
use gamemanager_plugin_utils::{
    backup_path, executable, plain_directory, plain_file, read_version, recover as recover_backup,
    remove_path, require_installed,
};

/// Reads the one installed version without network access.
///
/// # Errors
///
/// Returns an error when an existing version marker cannot be read.
pub fn installed(root: &Path) -> io::Result<Option<String>> {
    let directory = Component::Nwjs.directory(root);
    let ready = executable(&directory.join("nw")) && plain_file(&directory.join("icudtl.dat"));
    if !plain_directory(&directory) || !ready {
        return Ok(None);
    }
    read_version(&directory)
}

/// Installs NW.js, reusing a complete installation offline.
///
/// The caller must hold the shared component lock.
///
/// # Errors
///
/// Returns an error for unsupported platforms, downloads, invalid archives, or
/// filesystem failures.
pub fn install(
    root: &Path,
    parent: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    crate::runtime::install(root, parent, progress)
}

/// Restores a complete backup left by an interrupted replacement.
///
/// The caller must hold the shared component lock.
///
/// # Errors
///
/// Returns an error when the backup cannot be inspected, restored, or removed.
pub fn recover(root: &Path) -> io::Result<()> {
    recover_backup(&Component::Nwjs.directory(root))
}

/// Removes the shared NW.js runtime files, leaving every game and save
/// untouched.
///
/// The caller must hold the shared component lock.
///
/// # Errors
///
/// Returns an error if the runtime or a backup cannot be removed.
pub fn remove(root: &Path) -> io::Result<()> {
    let directory = Component::Nwjs.directory(root);
    remove_path(&directory)?;
    remove_path(&backup_path(&directory))
}

/// Fails early when the shared NW.js runtime is unavailable.
///
/// # Errors
///
/// Returns a not-found error with installation guidance when NW.js is absent.
pub fn require(root: &Path) -> io::Result<()> {
    require_installed(
        Component::Nwjs.label(),
        Component::Nwjs.key(),
        installed(root)?.is_some(),
    )
}
