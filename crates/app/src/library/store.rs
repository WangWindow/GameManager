//! Locked, atomically published snapshot storage.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use gamemanager_config::Paths;

use gamemanager_config::Preferences;
use gamemanager_core::{Game, invalid, validate_game_prefix, validate_text};

/// On-disk snapshot schema understood by this build.
const VERSION: u32 = 2;

/// Complete persisted library state, validated before use.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub(super) version: u32,
    pub(super) next_id: u64,
    #[serde(default)]
    pub(super) preferences: Preferences,
    pub(super) games: Vec<Game>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            version: VERSION,
            next_id: 1,
            preferences: Preferences::default(),
            games: Vec::new(),
        }
    }
}

impl Snapshot {
    fn validate(&self) -> io::Result<()> {
        if self.version != VERSION {
            return Err(invalid(&format!(
                "unsupported library version {}; reimport legacy games into a fresh library",
                self.version
            )));
        }
        let mut ids = HashSet::new();
        let mut paths = HashSet::new();
        let mut highest = 0;
        for game in &self.games {
            validate_text(&game.title, &game.arguments)?;
            game.target.validate_shape()?;
            validate_game_prefix(game.target.kind(), game.wine_prefix.as_deref())?;
            if !game.root.is_absolute() || !game.target.path().starts_with(&game.root) {
                return Err(invalid(
                    "game directory must contain its absolute target path",
                ));
            }
            if game.cover.as_ref().is_some_and(|p| !p.is_absolute()) {
                return Err(invalid("cover path must be absolute"));
            }
            if game.id == 0 || !ids.insert(game.id) || !paths.insert(game.target.path()) {
                return Err(invalid("duplicate or invalid game record"));
            }
            highest = highest.max(game.id);
        }
        if self.next_id <= highest {
            return Err(invalid("next_id must exceed all game IDs"));
        }
        Ok(())
    }
}

/// Serializes a snapshot under an exclusive lock and publishes it atomically.
pub(super) fn mutate<T>(
    paths: &Paths,
    change: impl FnOnce(&mut Snapshot) -> io::Result<(T, bool)>,
) -> io::Result<T> {
    fs::create_dir_all(paths.root())?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(paths.root().join("library.lock"))?;
    lock.lock()?;
    let mut snapshot = load(paths)?;
    let (result, dirty) = change(&mut snapshot)?;
    if dirty {
        save(paths, &snapshot)?;
    }
    Ok(result)
}

pub(super) fn load(paths: &Paths) -> io::Result<Snapshot> {
    let text = match fs::read_to_string(paths.library()) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Snapshot::default()),
        Err(error) => return Err(error),
    };
    let snapshot: Snapshot =
        toml::from_str(&text).map_err(|e| invalid(&format!("invalid library: {e}")))?;
    snapshot.validate()?;
    Ok(snapshot)
}

fn save(paths: &Paths, snapshot: &Snapshot) -> io::Result<()> {
    let text = toml::to_string_pretty(snapshot).map_err(io::Error::other)?;
    let mut temporary = NamedTempFile::new_in(paths.root())?;
    temporary.write_all(text.as_bytes())?;
    temporary.as_file().sync_all()?;
    temporary
        .persist(paths.library())
        .map_err(|error| error.error)?;
    File::open(paths.root())?.sync_all()
}
