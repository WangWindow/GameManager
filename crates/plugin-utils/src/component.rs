//! Shared component publication, locking, filesystem, and version helpers.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub enum InstallMode {
    Reuse,
    Refresh,
}

/// Reads an installed version marker written by [`write_version`].
///
/// # Errors
///
/// Returns an error when an existing version marker cannot be read or holds an
/// invalid value. A missing marker yields `None`.
pub fn read_version(directory: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(directory.join("version")) {
        Ok(version) if valid_version(version.trim()) => Ok(Some(version.trim().to_owned())),
        Ok(_) => Err(gamemanager_core::invalid(
            "invalid installed component version",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Fails early when a shared component is unavailable.
///
/// The caller performs its own component-specific readiness check and passes
/// the component's display label, stable key, and installed state so the
/// user-facing message stays consistent without depending on a component enum.
///
/// # Errors
///
/// Returns [`io::ErrorKind::NotFound`] with installation guidance when the
/// component is not installed.
pub fn require_installed(label: &str, key: &str, installed: bool) -> io::Result<()> {
    if installed {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "{label} is not installed; open Components or run gamemanager component install {key}",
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

/// Recovers or cleans up a backup left by an interrupted directory replacement.
///
/// Callers must serialize publication with [`component_lock`].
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

/// Atomically publishes a staged directory, keeping the previous one as a
/// backup until the new runtime is active.
///
/// Callers must serialize publication with [`component_lock`].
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
