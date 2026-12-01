//! Shared component inspection, install, update, remove, and publication helpers.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

use gamemanager_config::Paths;
use gamemanager_core::{Component, OperationProgress};
use gamemanager_log as logging;

use crate::runtime_nwjs as nwjs;
use crate::runtime_umu as umu;

#[derive(Clone, Copy)]
pub enum InstallMode {
    Reuse,
    Refresh,
}

/// Reads the one installed version without network access.
///
/// # Errors
///
/// Returns an error when an existing version marker cannot be read.
pub fn installed(component: Component, root: &Path) -> io::Result<Option<String>> {
    let directory = component.directory(root);
    let ready = match component {
        Component::Nwjs => {
            executable(&directory.join("nw")) && plain_file(&directory.join("icudtl.dat"))
        }
        Component::Umu => {
            plain_file(&directory.join("umu-run"))
                && executable(&gamemanager_config::python_path(root))
        }
    };
    if !plain_directory(&directory) || !ready {
        return Ok(None);
    }
    match fs::read_to_string(directory.join("version")) {
        Ok(version) if valid_version(version.trim()) => Ok(Some(version.trim().to_owned())),
        Ok(_) => Err(gamemanager_core::invalid(
            "invalid installed component version",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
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
    // UMU publishes only its launcher file and never replaces its directory, so
    // generic recovery could delete a backup that contains a preserved prefix.
    if matches!(component, Component::Nwjs) {
        recover(&component.directory(root))?;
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
        Component::Umu => remove_umu(&directory),
        Component::Nwjs => {
            remove_path(&directory)?;
            remove_path(&backup)
        }
    }
}

/// Removes only UMU-owned launcher files. The default Wine prefix and any
/// backup directory are deliberately preserved.
fn remove_umu(directory: &Path) -> io::Result<()> {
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

/// Fails early when a runner's shared component is unavailable.
pub fn require(component: Component, root: &Path) -> io::Result<()> {
    if installed(component, root)?.is_some() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "{} is not installed; open Components or run gamemanager component install {}",
                component.label(),
                component.key(),
            ),
        ))
    }
}

pub fn valid_version(version: &str) -> bool {
    version.len() <= 64
        && version.split('.').count() >= 2
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

pub fn write_version(directory: &Path, version: &str) -> io::Result<()> {
    use std::io::Write as _;

    let mut marker = tempfile::NamedTempFile::new_in(directory)?;
    marker.write_all(version.as_bytes())?;
    marker.as_file().sync_all()?;
    marker
        .persist(directory.join("version"))
        .map_err(|error| error.error)?;
    Ok(())
}

pub fn component_lock(parent: &Path) -> io::Result<File> {
    ensure_directory(parent)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(parent.join(".components.lock"))?;
    file.lock()?;
    Ok(file)
}

pub fn ensure_directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if !plain_directory(path) {
        return Err(gamemanager_core::invalid(
            "managed directory must not be a symlink",
        ));
    }
    Ok(())
}

pub fn plain_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

pub fn plain_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
}

pub fn executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

pub fn make_executable(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    if !plain_file(path) {
        return Err(gamemanager_core::invalid(
            "runtime executable must be a regular file",
        ));
    }
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

pub fn backup_path(target: &Path) -> PathBuf {
    target.with_extension("previous")
}

pub fn recover(target: &Path) -> io::Result<()> {
    let backup = backup_path(target);
    if fs::symlink_metadata(&backup).is_ok() {
        if fs::symlink_metadata(target).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
            fs::rename(backup, target)?;
        } else if plain_directory(target) && plain_file(&target.join("version")) {
            remove_path(&backup)?;
        } else {
            return Err(gamemanager_core::invalid(&format!(
                "unfinished component replacement at {}",
                backup.display()
            )));
        }
    }
    Ok(())
}

pub fn replace_directory(staged: &Path, target: &Path) -> io::Result<()> {
    let backup = backup_path(target);
    recover(target)?;
    let old = match fs::symlink_metadata(target) {
        Ok(_) => {
            fs::rename(target, &backup)?;
            true
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => return Err(error),
    };
    if let Err(error) = fs::rename(staged, target) {
        if old && let Err(rollback) = fs::rename(&backup, target) {
            return Err(io::Error::other(format!(
                "publication failed: {error}; restore failed: {rollback}"
            )));
        }
        return Err(error);
    }
    File::open(
        target
            .parent()
            .expect("managed runtime has a parent directory"),
    )?
    .sync_all()?;
    if old {
        remove_path(&backup).map_err(|error| {
            io::Error::other(format!(
                "new runtime is active, but old runtime cleanup failed: {error}"
            ))
        })?;
    }
    Ok(())
}

pub fn remove_path(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_require_at_least_two_numeric_parts() {
        assert!(valid_version("1.4.4"));
        assert!(!valid_version("11.0-2e"));
        assert!(!valid_version("1"));
        assert!(!valid_version("1..2"));
        assert!(!valid_version("abc"));
        assert!(!valid_version(""));
    }
}
