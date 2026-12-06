//! UMU-managed Wine prefixes: one default prefix plus named, user-created prefixes.

use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use gamemanager_config::Paths;
use gamemanager_core::{invalid, is_windows, validate_wine_prefix_id};
use gamemanager_log as logging;
use gamemanager_plugin_utils::{component_lock, ensure_directory, plain_directory, plain_file};

use crate::component;

/// The default Wine prefix used by existing UMU games.
pub fn prefix(root: &Path) -> PathBuf {
    Paths::new(root.to_path_buf()).wine()
}

/// Directory containing named Wine prefixes, outside the UMU installation.
fn prefixes_root(root: &Path) -> PathBuf {
    root.join("wine-prefixes")
}

/// Rejects a managed prefix root that would redirect writes through a symlink.
fn checked_prefixes_root(root: &Path) -> io::Result<PathBuf> {
    let path = prefixes_root(root);
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(invalid(
            "the managed Wine prefixes directory must not be a symlink",
        )),
        Ok(meta) if !meta.is_dir() => Err(invalid(
            "the managed Wine prefixes path must be a directory",
        )),
        Ok(_) => Ok(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(error) => Err(error),
    }
}

/// Lists named Wine prefixes without creating anything. The default prefix is
/// omitted because it has no identifier. Ordering is stable by identifier.
///
/// # Errors
///
/// Returns an error when the managed prefixes root is a symlink, is not a
/// directory, or cannot be read.
pub fn wine_list(root: &Path) -> io::Result<Vec<(String, PathBuf, bool)>> {
    let directory = checked_prefixes_root(root)?;
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut prefixes = Vec::new();
    for entry in entries {
        let entry = entry?;
        let Some(id) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if validate_wine_prefix_id(&id).is_err() || !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        let ready = prefix_ready(&path);
        prefixes.push((id, path, ready));
    }
    prefixes.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(prefixes)
}

/// Resolves a validated Wine prefix selection to its path.
///
/// `None` keeps the existing default at `<root>/runtimes/umu/wine`; a named
/// prefix lives at `<root>/wine-prefixes/<id>`, outside the UMU installation.
///
/// # Errors
///
/// Returns an error for an invalid identifier, a symlinked prefixes root, or a
/// filesystem inspection failure.
pub fn wine_prefix_path(root: &Path, id: Option<&str>) -> io::Result<PathBuf> {
    match id {
        None => Ok(prefix(root)),
        Some(id) => {
            validate_wine_prefix_id(id)?;
            Ok(checked_prefixes_root(root)?.join(id))
        }
    }
}

/// A prefix is usable when Proton has written its registry and drive tree.
/// Symlinked prefixes and prefix entries are rejected.
pub fn prefix_ready(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
        && plain_file(&path.join("system.reg"))
        && plain_directory(&path.join("drive_c"))
}

/// Initializes or repairs the default prefix by running `wineboot` through UMU.
///
/// Kept as a compatibility shim for callers that predate named prefixes.
///
/// # Errors
///
/// Returns an error when UMU is not installed, the command fails, or the
/// resulting prefix is incomplete.
pub fn prepare(root: &Path) -> io::Result<()> {
    prepare_wine_prefix(root, None)
}

/// A prefix shim that always resolves to the default prefix.
pub fn ready(root: &Path) -> bool {
    prefix_ready(&prefix(root))
}

/// Initializes or repairs a default or named Wine prefix through UMU.
///
/// Named prefixes share UMU's Proton and Steam Runtime installation. Preparation
/// is serialized with component changes using the component lock.
///
/// # Errors
///
/// Returns an error for an invalid prefix identifier, a symlinked managed root,
/// a missing UMU component, a failed `wineboot`, or an incomplete prefix.
pub fn prepare_wine_prefix(root: &Path, id: Option<&str>) -> io::Result<()> {
    component::require(root)?;
    let prefix = wine_prefix_path(root, id)?;
    logging::info!("preparing Wine prefix at {}", prefix.display());
    let _lock = component_lock(&Paths::new(root.to_path_buf()).runtimes())?;
    // Re-check under the lock so a concurrent uninstall cannot remove the
    // launcher between validation and preparation.
    component::require(root)?;
    if let Some(id) = id {
        // Re-check the managed root while holding the component lock.
        let prefixes = checked_prefixes_root(root)?;
        logging::debug!("preparing named Wine prefix {id}");
        ensure_directory(&prefixes)?;
    }
    ensure_directory(&prefix)?;
    let gameid = match id {
        None => "umu-default".to_owned(),
        Some(id) => format!("gm-prefix-{id}"),
    };
    // A fixed Windows system path avoids UMU resolving a bare command against
    // the caller's working directory. `-u` updates an existing prefix.
    let mut command = crate::umu::launcher(
        root,
        &prefix,
        Path::new(r"C:\windows\system32\wineboot.exe"),
        &gameid,
    )?;
    command.arg("-u");
    let output = command.output()?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr.lines().rev().take(6).collect::<Vec<_>>();
        return Err(io::Error::other(format!(
            "Wine prefix preparation failed: {}",
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )));
    }
    if !prefix_ready(&prefix) {
        return Err(io::Error::other(
            "Wine prefix preparation finished without a usable prefix",
        ));
    }
    logging::info!("Wine prefix is ready at {}", prefix.display());
    Ok(())
}

/// Stages an unlinked, idle named prefix for removal.
///
/// The caller must hold the component lock and the profile-use lock, and must
/// have checked library references under the library lock. This function
/// rechecks the managed path and refuses a prefix whose `WINEPREFIX` or
/// `STEAM_COMPAT_DATA_PATH` is present in a readable process environment, then
/// renames it to a tombstone in the managed parent. The caller releases the
/// locks before [`finish_wine_prefix_removal`].
///
/// # Errors
///
/// Returns an error for the default prefix, an invalid or missing path, a
/// symlink, a detected running process, or a filesystem failure.
pub fn stage_wine_prefix_removal(root: &Path, id: &str) -> io::Result<PathBuf> {
    validate_wine_prefix_id(id)?;
    let path = wine_prefix_path(root, Some(id))?;
    let parent = checked_prefixes_root(root)?;
    if path.parent() != Some(parent.as_path()) {
        return Err(invalid("Wine prefix is outside the managed directory"));
    }
    let metadata = fs::symlink_metadata(&path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(invalid("Wine prefix must be a real directory, not a link"));
    }
    if prefix_in_use(&path)? {
        return Err(invalid(
            "Wine prefix is in use by a running process; close it and try again",
        ));
    }
    let tombstone = parent.join(format!(".gamemanager-removing-{id}"));
    if fs::symlink_metadata(&tombstone).is_ok() {
        return Err(invalid("a previous prefix removal is still unfinished"));
    }
    fs::rename(&path, &tombstone)?;
    Ok(tombstone)
}

/// Deletes a staged prefix after the caller has released the locks.
///
/// # Errors
///
/// Returns a filesystem error if the tombstone cannot be removed.
pub fn finish_wine_prefix_removal(tombstone: &Path) -> io::Result<()> {
    fs::remove_dir_all(tombstone)
}

/// Removes an unlinked, idle named prefix in one call, holding no locks.
///
/// The service uses the staged form under its locks; this wrapper is for
/// callers that already serialize access.
///
/// # Errors
///
/// Returns the same errors as [`stage_wine_prefix_removal`], or a filesystem
/// error during removal.
pub fn remove_wine_prefix(root: &Path, id: &str) -> io::Result<()> {
    let tombstone = stage_wine_prefix_removal(root, id)?;
    finish_wine_prefix_removal(&tombstone)
}

/// Whether a readable process environment selects this prefix.
fn prefix_in_use(prefix: &Path) -> io::Result<bool> {
    let target = prefix.canonicalize()?;
    let target_pfx = target
        .join("pfx")
        .canonicalize()
        .unwrap_or_else(|_| target.join("pfx"));
    let current = std::process::id();
    for entry in fs::read_dir("/proc")? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Ok(pid) = name.parse::<u32>() else {
            continue;
        };
        if pid == current {
            continue;
        }
        let environ = match fs::read(format!("/proc/{pid}/environ")) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            // A process can exit between readdir and open; ESRCH is not a blocker.
            Err(error) if error.raw_os_error() == Some(3) => continue,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                // A non-dumpable process can hide its environment. Only treat
                // that as a blocker when the process looks like Wine/UMU;
                // unrelated system processes must not prevent cleanup.
                if process_looks_like_wine(pid) {
                    return Err(io::Error::other(format!(
                        "cannot read the environment of Wine process {pid}; close it and try again"
                    )));
                }
                let _ = error;
                continue;
            }
            Err(error) => return Err(error),
        };
        for item in environ.split(|byte| *byte == 0) {
            let Some(equal) = item.iter().position(|byte| *byte == b'=') else {
                continue;
            };
            let (key, value) = (&item[..equal], &item[equal + 1..]);
            if key != b"WINEPREFIX" && key != b"STEAM_COMPAT_DATA_PATH" {
                continue;
            }
            if value.is_empty() {
                continue;
            }
            let selected = Path::new(std::ffi::OsStr::from_bytes(value));
            let resolved = selected
                .canonicalize()
                .unwrap_or_else(|_| selected.to_path_buf());
            if resolved == target || resolved == target_pfx {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn process_looks_like_wine(pid: u32) -> bool {
    let mut text = String::new();
    for file in ["comm", "cmdline"] {
        if let Ok(bytes) = fs::read(format!("/proc/{pid}/{file}")) {
            text.push_str(&String::from_utf8_lossy(&bytes));
            text.push(' ');
        }
    }
    let text = text.to_ascii_lowercase();
    text.contains("wine") || text.contains("umu") || text.contains("proton")
}

/// Starts a Wine tool in the selected prefix without waiting for it to exit.
///
/// `None` runs the fixed Windows `winecfg.exe`; a path must be an explicitly
/// chosen Windows PE executable. Tool stdin/stdout/stderr are detached so a
/// GUI tool cannot flood the desktop; spawn failure is returned, while a later
/// nonzero exit is logged by the reaper. Callers own any terminal or
/// embedded-video integration.
///
/// # Errors
///
/// Returns an error for an invalid or missing prefix, an invalid tool program,
/// a missing UMU component, or a spawn failure. `Ok` means the process was
/// handed off, not that the tool exited successfully.
pub fn start_wine_tool(root: &Path, id: Option<&str>, program: Option<&Path>) -> io::Result<()> {
    component::require(root)?;
    let prefix = wine_prefix_path(root, id)?;
    if !prefix_ready(&prefix) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the selected Wine prefix is not ready; create or repair it in Manage > Components",
        ));
    }
    let tool = match program {
        // Fixed Windows system path: never resolve through the current directory.
        None => PathBuf::from(r"C:\windows\system32\winecfg.exe"),
        Some(program) => {
            validate_tool(program)?;
            program.to_path_buf()
        }
    };
    let gameid = match id {
        None => "umu-default".to_owned(),
        Some(id) => format!("gm-prefix-{id}"),
    };
    let mut command = crate::umu::launcher(root, &prefix, &tool, &gameid)?;
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    logging::info!("starting Wine tool {:?} in {}", tool, prefix.display());
    let mut child = command.spawn().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cannot start {tool:?}: {error}; check the Wine tool settings"),
        )
    })?;
    logging::info!("started Wine tool pid={}", child.id());
    std::thread::Builder::new()
        .name("wine-tool-reaper".into())
        .spawn(move || match child.wait() {
            Ok(status) if !status.success() => {
                logging::error!("Wine tool exited with status {status}");
            }
            Ok(_) => logging::debug!("Wine tool exited"),
            Err(error) => logging::error!("cannot reap Wine tool: {error}"),
        })?;
    Ok(())
}

fn validate_tool(program: &Path) -> io::Result<()> {
    if !program.is_absolute() {
        return Err(invalid("a Wine tool must be an absolute path"));
    }
    if !fs::metadata(program)?.is_file() {
        return Err(invalid("a Wine tool must be a regular file"));
    }
    if !is_windows(program)? {
        return Err(invalid("a Wine tool must be a Windows PE executable"));
    }
    Ok(())
}
