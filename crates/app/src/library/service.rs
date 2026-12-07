//! The lazily opened game library service.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gamemanager_api::ProfileSummary;
use gamemanager_config::{Paths, Preferences};

use gamemanager_core::{Game, NewGame, invalid};
use uuid::Uuid;

use super::{profile_use::ProfileUse, store};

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

    /// Writable data for a stable profile UUID; title and runner changes keep it.
    pub fn profile(&self, profile_id: &str) -> PathBuf {
        self.paths.profile(profile_id)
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

    pub(crate) fn game_and_preferences(&self, id: u64) -> io::Result<(Game, Preferences)> {
        let snapshot = store::load(&self.paths)?;
        let game = snapshot
            .games
            .into_iter()
            .find(|game| game.id == id)
            .ok_or_else(|| not_found(id))?;
        Ok((game, snapshot.preferences))
    }

    pub(crate) fn check_profile_for_launch(&self, game: &Game) -> io::Result<()> {
        for directory in [self.paths.profiles(), self.profile(&game.profile_id)] {
            match fs::symlink_metadata(directory) {
                Ok(metadata) if metadata.is_dir() => {}
                Ok(_) => return Err(invalid("the profile path must be a real directory")),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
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
                let id = snapshot.next_id;
                snapshot.next_id = id
                    .checked_add(1)
                    .ok_or_else(|| invalid("game IDs exhausted"))?;
                let profile_id = loop {
                    let profile_id = new_profile_id();
                    let used = snapshot
                        .games
                        .iter()
                        .any(|game| game.profile_id == profile_id);
                    let directory = self.profile(&profile_id);
                    let free = matches!(
                        fs::symlink_metadata(&directory),
                        Err(error) if error.kind() == io::ErrorKind::NotFound
                    );
                    if !used && free {
                        break profile_id;
                    }
                };
                let game = Game {
                    id,
                    profile_id,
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

    /// Lists active and unused profiles for the unified management view.
    ///
    /// Active games are always listed, even when their profile directory was never
    /// created or is unsafe. Unused entries are limited to canonical decimal
    /// directory names under `profiles`, excluding symbolic links and aliases.
    /// Apparent sizes are tallied only here, never during snapshot loading, and
    /// are `None` when a profile is uncreated, unsafe, or unreadable.
    ///
    /// # Errors
    ///
    /// Returns an error when the profiles directory exists but cannot be read.
    pub fn profiles(&self, games: &[Game]) -> io::Result<Vec<ProfileSummary>> {
        let root_safe = self.profile_root_is_plain()?;
        let mut profiles = BTreeMap::new();
        for game in games {
            let directory = self.paths.profile(&game.profile_id);
            let exists = root_safe && is_plain_directory(&directory);
            let bytes = if exists {
                directory_size(&directory)
            } else {
                None
            };
            profiles.insert(
                game.profile_id.clone(),
                ProfileSummary {
                    profile_id: game.profile_id.clone(),
                    game_id: Some(game.id),
                    directory,
                    game_title: Some(game.title.clone()),
                    bytes,
                    exists,
                },
            );
        }
        if !root_safe {
            return Ok(profiles.into_values().collect());
        }
        for entry in fs::read_dir(self.paths.profiles())? {
            let entry = entry?;
            let Some(profile_id) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if Uuid::parse_str(&profile_id).is_err() || profiles.contains_key(&profile_id) {
                continue;
            }
            let file_type = entry.file_type()?;
            if !file_type.is_dir() || file_type.is_symlink() {
                continue;
            }
            let directory = entry.path();
            let bytes = directory_size(&directory);
            profiles.insert(
                profile_id.clone(),
                ProfileSummary {
                    profile_id,
                    game_id: None,
                    directory,
                    game_title: None,
                    bytes,
                    exists: true,
                },
            );
        }
        let mut profiles: Vec<_> = profiles.into_values().collect();
        profiles.sort_by(|left, right| {
            left.game_id
                .unwrap_or(u64::MAX)
                .cmp(&right.game_id.unwrap_or(u64::MAX))
                .then_with(|| left.profile_id.cmp(&right.profile_id))
        });
        Ok(profiles)
    }

    fn profile_root_is_plain(&self) -> io::Result<bool> {
        match fs::symlink_metadata(self.paths.profiles()) {
            Ok(metadata) => Ok(metadata.is_dir() && !metadata.file_type().is_symlink()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Deletes an unlinked numeric profile under both library and profile locks.
    ///
    /// Rejects profiles linked to games, known running processes, and symbolic
    /// links or non-directories at the profile path or its parent.
    ///
    /// # Errors
    ///
    /// Returns an error for an active or unsafe profile, a symlinked or
    /// non-directory profiles root, or a filesystem failure. The library snapshot
    /// itself is not modified.
    pub fn remove_orphan_profile(&self, profile_id: &str) -> io::Result<()> {
        if !is_profile_component(profile_id) {
            return Err(invalid("invalid profile identifier"));
        }
        let profile_use = ProfileUse::lock(self.root())?;
        store::mutate(&self.paths, |snapshot| {
            if snapshot
                .games
                .iter()
                .any(|game| game.profile_id == profile_id)
            {
                return Err(invalid("profile belongs to a current game"));
            }
            let root = self.paths.profiles();
            match fs::symlink_metadata(&root) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
                Ok(_) => {
                    return Err(invalid(
                        "profiles directory must be a real directory, not a link",
                    ));
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(((), false));
                }
                Err(error) => return Err(error),
            }
            let path = self.paths.profile(profile_id);
            match fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
                    profile_use.check_deletion(&path)?;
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

    /// Stages an unlinked named Wine prefix while holding the library lock.
    ///
    /// The callback renames the prefix to a tombstone; the caller releases the
    /// locks before deleting it.
    ///
    /// # Errors
    ///
    /// Returns an error if a game still references the prefix, or if the
    /// caller's staging callback fails. The library snapshot is not changed.
    pub fn remove_wine_prefix<T>(
        &self,
        id: &str,
        stage: impl FnOnce() -> io::Result<T>,
    ) -> io::Result<T> {
        store::mutate(&self.paths, |snapshot| {
            if snapshot
                .games
                .iter()
                .any(|game| game.wine_prefix.as_deref() == Some(id))
            {
                return Err(invalid("Wine prefix is assigned to a game"));
            }
            let tombstone = stage()?;
            Ok((tombstone, false))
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

/// Generates a new profile directory name.
fn new_profile_id() -> String {
    Uuid::new_v4().hyphenated().to_string()
}

/// Accepts a single safe path component for a profile directory.
pub(crate) fn is_profile_component(profile_id: &str) -> bool {
    Uuid::parse_str(profile_id).is_ok()
        && profile_id != "."
        && profile_id != ".."
        && !profile_id.contains('/')
        && !profile_id.contains('\0')
}

fn is_plain_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

/// Sums apparent file sizes recursively without following symbolic links.
fn directory_size(path: &Path) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(directory).ok()?;
        for entry in entries {
            let entry = entry.ok()?;
            let file_type = entry.file_type().ok()?;
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                pending.push(entry.path());
            } else if file_type.is_file() {
                total = total.checked_add(entry.metadata().ok()?.len())?;
            }
        }
    }
    Some(total)
}

fn not_found(id: u64) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("game {id} not found"))
}
