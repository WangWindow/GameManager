//! The lazily opened game library service.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gamemanager_config::{Paths, Preferences};

use gamemanager_core::{Game, NewGame, invalid};

use super::store;

/// A lazily opened library rooted at an absolute application-data directory.
#[derive(Clone, Debug)]
pub struct Library {
    paths: Paths,
}

impl Library {
    /// Creates a handle; no files are opened until an operation needs them.
    pub fn new(root: PathBuf) -> Self {
        Self {
            paths: Paths::new(root),
        }
    }

    /// Application data root shared with component management.
    pub fn root(&self) -> &Path {
        self.paths.root()
    }

    /// Writable data for a stable game ID; title and runner changes keep it.
    pub fn profile(&self, id: u64) -> PathBuf {
        self.paths.profile(id)
    }

    /// Reads metadata without creating directories or validating attached drives.
    ///
    /// # Errors
    ///
    /// Returns an error for unreadable, corrupt, or unsupported snapshots.
    pub fn list(&self) -> io::Result<Vec<Game>> {
        Ok(store::load(&self.paths)?.games)
    }

    /// Reads saved preferences, or defaults on a new installation.
    ///
    /// # Errors
    ///
    /// Returns an error if the snapshot is invalid or unreadable.
    pub fn preferences(&self) -> io::Result<Preferences> {
        Ok(store::load(&self.paths)?.preferences)
    }

    /// Stores preferences under the same lock as game mutations.
    ///
    /// # Errors
    ///
    /// Returns an error if storage cannot be locked, read, or published.
    pub fn set_preferences(&self, preferences: Preferences) -> io::Result<()> {
        store::mutate(&self.paths, |snapshot| {
            snapshot.preferences = preferences;
            Ok(((), true))
        })
    }

    /// Imports selected entries as one snapshot transaction.
    ///
    /// # Errors
    ///
    /// Returns an error before publishing if any entry is invalid or storage
    /// fails. Duplicate canonical inputs are skipped, including within a batch.
    pub fn add(&self, entries: Vec<NewGame>) -> io::Result<Vec<Game>> {
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let prepared = entries
            .into_iter()
            .map(NewGame::prepare)
            .collect::<io::Result<Vec<_>>>()?;
        store::mutate(&self.paths, |snapshot| {
            let mut known: HashSet<_> = snapshot
                .games
                .iter()
                .map(|g| g.target.path().to_path_buf())
                .collect();
            let mut added = Vec::new();
            for entry in prepared {
                if !known.insert(entry.target.path().to_path_buf()) {
                    continue;
                }
                let id = loop {
                    let id = snapshot.next_id;
                    snapshot.next_id = id
                        .checked_add(1)
                        .ok_or_else(|| invalid("game IDs exhausted"))?;
                    match fs::symlink_metadata(self.profile(id)) {
                        Err(error) if error.kind() == io::ErrorKind::NotFound => break id,
                        Err(error) => return Err(error),
                        Ok(_) => continue,
                    }
                };
                let game = Game {
                    id,
                    title: entry.title,
                    root: entry.root.expect("prepared imports have a canonical root"),
                    target: entry.target,
                    arguments: entry.arguments,
                    cover: entry.cover,
                    wine_prefix: entry.wine_prefix,
                };
                snapshot.games.push(game.clone());
                added.push(game);
            }
            let dirty = !added.is_empty();
            Ok((added, dirty))
        })
    }

    /// Saves an explicit target without silently choosing another runner.
    ///
    /// # Errors
    ///
    /// Returns an error for incompatible inputs, duplicates, missing IDs, or
    /// storage failure. No partial metadata changes are published.
    pub fn update(&self, id: u64, edit: NewGame) -> io::Result<Game> {
        let edit = edit.prepare()?;
        store::mutate(&self.paths, |snapshot| {
            if snapshot
                .games
                .iter()
                .any(|g| g.id != id && g.target.path() == edit.target.path())
            {
                return Err(invalid("entry is already in the library"));
            }
            let game = snapshot
                .games
                .iter_mut()
                .find(|g| g.id == id)
                .ok_or_else(|| not_found(id))?;
            game.title = edit.title;
            game.root = edit.root.expect("prepared edits have a canonical root");
            game.target = edit.target;
            game.arguments = edit.arguments;
            game.cover = edit.cover;
            game.wine_prefix = edit.wine_prefix;
            Ok((game.clone(), true))
        })
    }

    /// Lists preserved profile directories that no current game references.
    ///
    /// Non-numeric entries, files, and symbolic links are ignored; they are
    /// never offered for deletion.
    ///
    /// # Errors
    ///
    /// Returns an error when the profiles directory exists but cannot be read.
    pub fn orphan_profiles(&self, games: &[Game]) -> io::Result<Vec<(u64, PathBuf)>> {
        let entries = match fs::read_dir(self.paths.profiles()) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let active: HashSet<u64> = games.iter().map(|game| game.id).collect();
        let mut profiles = Vec::new();
        for entry in entries {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let Ok(id) = name.parse::<u64>() else {
                continue;
            };
            if id == 0 || active.contains(&id) {
                continue;
            }
            let file_type = entry.file_type()?;
            if !file_type.is_dir() || file_type.is_symlink() {
                continue;
            }
            profiles.push((id, entry.path()));
        }
        profiles.sort_by_key(|(id, _)| *id);
        Ok(profiles)
    }

    /// Deletes an unused numeric profile directory under the library lock.
    ///
    /// Active profiles, symbolic links, and non-directories are rejected.
    ///
    /// # Errors
    ///
    /// Returns an error for an active or unsafe profile, or a filesystem
    /// failure. The library snapshot itself is not modified.
    pub fn remove_orphan_profile(&self, id: u64) -> io::Result<()> {
        if id == 0 {
            return Err(not_found(id));
        }
        store::mutate(&self.paths, |snapshot| {
            if snapshot.games.iter().any(|game| game.id == id) {
                return Err(invalid("profile belongs to a current game"));
            }
            let path = self.paths.profile(id);
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
                    fs::remove_dir_all(path)?;
                }
                Ok(_) => {
                    return Err(invalid("unused profile must be a directory, not a link"));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
            Ok(((), false))
        })
    }

    /// Removes only metadata. Reimporting receives a new profile ID.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown ID or storage failure.
    pub fn remove(&self, id: u64) -> io::Result<()> {
        store::mutate(&self.paths, |snapshot| {
            let position = snapshot
                .games
                .iter()
                .position(|g| g.id == id)
                .ok_or_else(|| not_found(id))?;
            snapshot.games.remove(position);
            Ok(((), true))
        })
    }
}

fn not_found(id: u64) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("game {id} not found"))
}
