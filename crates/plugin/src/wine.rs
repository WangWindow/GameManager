//! UMU-managed Wine prefixes: one default prefix plus named, user-created prefixes.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use gamemanager_config::Paths;
use gamemanager_core::{Component, invalid, is_windows, validate_wine_prefix_id};
use gamemanager_log as logging;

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
        && component::plain_file(&path.join("system.reg"))
        && component::plain_directory(&path.join("drive_c"))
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
    component::require(Component::Umu, root)?;
    let prefix = wine_prefix_path(root, id)?;
    logging::info!("preparing Wine prefix at {}", prefix.display());
    let _lock = component::component_lock(&Paths::new(root.to_path_buf()).runtimes())?;
    // Re-check under the lock so a concurrent uninstall cannot remove the
    // launcher between validation and preparation.
    component::require(Component::Umu, root)?;
    if let Some(id) = id {
        // Re-check the managed root while holding the component lock.
        let prefixes = checked_prefixes_root(root)?;
        logging::debug!("preparing named Wine prefix {id}");
        component::ensure_directory(&prefixes)?;
    }
    component::ensure_directory(&prefix)?;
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
    component::require(Component::Umu, root)?;
    let prefix = wine_prefix_path(root, id)?;
    if !prefix_ready(&prefix) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the selected Wine prefix is not ready; create it in Settings > Components > UMU",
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
