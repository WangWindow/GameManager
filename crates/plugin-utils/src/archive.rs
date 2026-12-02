//! Archive extraction and archive-safety checks.

use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::{Component as PathComponent, Path, PathBuf};

use tar::Archive;

use crate::component::ensure_directory;
use gamemanager_core::invalid;

pub const EXPANDED_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const ENTRY_LIMIT: usize = 10_000;

fn relative(path: &Path) -> io::Result<PathBuf> {
    let mut result = PathBuf::new();
    for part in path.components() {
        match part {
            PathComponent::Normal(value) => result.push(value),
            PathComponent::CurDir => {}
            _ => return Err(invalid("archive contains an unsafe path")),
        }
    }
    Ok(result)
}

/// Regular files are extracted before symlinks, so writes cannot follow links.
pub fn unpack(reader: impl Read, destination: &Path) -> io::Result<()> {
    use std::os::unix::fs as unix_fs;
    use std::os::unix::fs::PermissionsExt as _;
    ensure_directory(destination)?;
    let mut archive = Archive::new(reader);
    let mut expanded = 0_u64;
    let mut links = Vec::new();
    for (index, entry) in archive.entries()?.enumerate() {
        if index >= ENTRY_LIMIT {
            return Err(invalid("archive contains too many entries"));
        }
        let mut entry = entry?;
        expanded = expanded
            .checked_add(entry.size())
            .ok_or_else(|| invalid("archive is too large"))?;
        if expanded > EXPANDED_LIMIT {
            return Err(invalid("archive exceeds expanded size limit"));
        }
        let path = relative(&entry.path()?)?;
        let output = destination.join(&path);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(&output)?;
        } else if kind.is_file() {
            fs::create_dir_all(
                output
                    .parent()
                    .expect("archive output has an extraction root"),
            )?;
            let mut file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&output)?;
            io::copy(&mut entry, &mut file)?;
            fs::set_permissions(
                &output,
                fs::Permissions::from_mode(entry.header().mode()? & 0o777),
            )?;
        } else if kind.is_symlink() {
            let target = entry
                .link_name()?
                .ok_or_else(|| invalid("symlink has no target"))?
                .into_owned();
            links.push((path, target));
        } else {
            return Err(invalid("archive contains an unsupported entry type"));
        }
    }
    let link_paths: Vec<_> = links
        .iter()
        .map(|(path, _)| destination.join(path))
        .collect();
    for (path, target) in links {
        let mut resolved = path.parent().unwrap_or(Path::new("")).to_path_buf();
        for part in target.components() {
            match part {
                PathComponent::Normal(value) => resolved.push(value),
                PathComponent::CurDir => {}
                PathComponent::ParentDir if resolved.pop() => {}
                _ => {
                    return Err(invalid("archive symlink escapes extraction directory"));
                }
            }
        }
        let output = destination.join(&path);
        let mut ancestor = output.parent();
        while let Some(path) = ancestor {
            if path == destination {
                break;
            }
            if fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink()) {
                return Err(invalid("archive symlink parent is another link"));
            }
            ancestor = path.parent();
        }
        fs::create_dir_all(
            output
                .parent()
                .expect("archive link has an extraction root"),
        )?;
        unix_fs::symlink(target, output)?;
    }
    // Resolve the completed graph too: a lexically safe target can escape
    // through another symlink before processing a later `..` component.
    let root = fs::canonicalize(destination)?;
    for path in link_paths {
        if !fs::canonicalize(path)?.starts_with(&root) {
            return Err(invalid(
                "archive symlink chain escapes extraction directory",
            ));
        }
    }
    Ok(())
}

pub fn exact_file(reader: impl Read, expected: &Path, output: &Path, limit: u64) -> io::Result<()> {
    let mut archive = Archive::new(reader);
    let mut found = false;
    let mut expanded = 0_u64;
    for (index, entry) in archive.entries()?.enumerate() {
        if index >= ENTRY_LIMIT {
            return Err(invalid("archive contains too many entries"));
        }
        let mut entry = entry?;
        expanded = expanded.saturating_add(entry.size());
        if expanded > 256 * 1024 * 1024 {
            return Err(invalid("archive exceeds expanded size limit"));
        }
        if entry.path()?.as_ref() != expected {
            continue;
        }
        if found || !entry.header().entry_type().is_file() || entry.size() > limit {
            return Err(invalid(
                "archive runtime entry is duplicate, unsafe, or too large",
            ));
        }
        found = true;
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(output)?;
        io::copy(&mut entry, &mut file)?;
        file.sync_all()?;
    }
    if !found {
        return Err(invalid(
            "archive does not contain the required runtime entry",
        ));
    }
    Ok(())
}
