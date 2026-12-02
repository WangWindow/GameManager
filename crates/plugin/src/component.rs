//! Component lifecycle dispatch: locking, reuse, and delegation to the plugin
//! that owns each runtime's readiness and removal policy. NW.js backup recovery
//! stays explicit here because UMU's backup can hold a preserved Wine prefix.

use std::fs;
use std::io;
use std::path::Path;

use gamemanager_config::Paths;
use gamemanager_core::{Component, OperationProgress};
use gamemanager_log as logging;
use gamemanager_plugin_nwjs as nwjs;
use gamemanager_plugin_umu as umu;
use gamemanager_plugin_utils::{InstallMode, backup_path, component_lock, require_installed};

/// Reads the one installed version without network access.
///
/// # Errors
///
/// Returns an error when an existing version marker cannot be read.
pub fn installed(component: Component, root: &Path) -> io::Result<Option<String>> {
    match component {
        Component::Nwjs => nwjs::installed(root),
        Component::Umu => umu::installed(root),
    }
}

/// Installs a component; complete installations are reused offline.
///
/// # Errors
///
/// Returns an error for unsupported platforms, downloads, invalid archives,
/// or filesystem failures. No system Python or system runner is substituted.
pub fn install(component: Component, root: &Path) -> io::Result<()> {
    install_with_progress(component, root, &mut |_| {})
}

/// Installs a component while reporting download and preparation progress.
///
/// # Errors
///
/// Returns the same errors as [`install`].
pub fn install_with_progress(
    component: Component,
    root: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    change(component, root, InstallMode::Reuse, progress)
}

/// Updates NW.js, or repairs the pinned UMU launcher and Python dependency.
///
/// Close games using the component first.
///
/// # Errors
///
/// Returns installation errors or a cleanup error after a new runtime has
/// already been published. A failed publication keeps the previous runtime.
pub fn update(component: Component, root: &Path) -> io::Result<()> {
    update_with_progress(component, root, &mut |_| {})
}

/// Updates a component while reporting download and preparation progress.
///
/// # Errors
///
/// Returns the same errors as [`update`].
pub fn update_with_progress(
    component: Component,
    root: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    change(component, root, InstallMode::Refresh, progress)
}

fn change(
    component: Component,
    root: &Path,
    mode: InstallMode,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    logging::info!(
        "component {} {}",
        component.key(),
        if matches!(mode, InstallMode::Reuse) {
            "install"
        } else {
            "update"
        }
    );
    let parent = Paths::new(root.to_path_buf()).runtimes();
    let _lock = component_lock(&parent)?;
    // Only NW.js replaces its whole directory and can leave a recoverable
    // backup. UMU publishes just its launcher file and never replaces its
    // directory, so a leftover `umu.previous` may contain a preserved Wine
    // prefix that recovery would delete.
    if matches!(component, Component::Nwjs) {
        nwjs::recover(root)?;
    }
    if matches!(mode, InstallMode::Reuse) && installed(component, root)?.is_some() {
        return Ok(());
    }
    match component {
        Component::Nwjs => nwjs::install(root, &parent, progress),
        Component::Umu => umu::install(root, &parent, mode, progress),
    }?;
    logging::info!("component {} is ready", component.key());
    Ok(())
}

/// Removes shared runtime files, leaving every game and save untouched.
///
/// Close games using the component first. Python remains an internal cache.
/// Removing UMU keeps its Wine prefixes, including any backup that may contain
/// the default prefix, so prefix data is never destroyed by a component change.
///
/// # Errors
///
/// Returns an error if the component cannot be locked or removed.
pub fn remove(component: Component, root: &Path) -> io::Result<()> {
    logging::info!("removing component {}", component.key());
    let directory = component.directory(root);
    let backup = backup_path(&directory);
    let missing = |path: &Path| {
        matches!(
            fs::symlink_metadata(path),
            Err(error) if error.kind() == io::ErrorKind::NotFound
        )
    };
    if missing(&directory) && missing(&backup) {
        return Ok(());
    }
    let _lock = component_lock(&Paths::new(root.to_path_buf()).runtimes())?;
    match component {
        Component::Umu => umu::remove(root),
        Component::Nwjs => nwjs::remove(root),
    }
}

/// Fails early when a runner's shared component is unavailable.
///
/// # Errors
///
/// Returns a not-found error with installation guidance when the component is
/// absent.
pub fn require(component: Component, root: &Path) -> io::Result<()> {
    require_installed(
        component.label(),
        component.key(),
        installed(component, root)?.is_some(),
    )
}
