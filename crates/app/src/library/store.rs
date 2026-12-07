//! SQLite-backed library storage with schema and legacy-file migrations.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::Deserialize;
use uuid::Uuid;

use gamemanager_config::Paths;
use gamemanager_config::Preferences;
use gamemanager_core::{Game, invalid, validate_game_prefix, validate_text};

type StoreResult<T> = Result<T, StoreError>;

#[derive(Debug)]
enum StoreError {
    Io(io::Error),
    Db(rusqlite::Error),
}

impl From<io::Error> for StoreError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Db(error)
    }
}

impl From<StoreError> for io::Error {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Io(error) => error,
            StoreError::Db(error) => io::Error::other(error),
        }
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => error.fmt(formatter),
            Self::Db(error) => error.fmt(formatter),
        }
    }
}

/// Current database schema version.
const SCHEMA_VERSION: u32 = 1;

/// Fixed namespace for UUIDs assigned while importing the old TOML file.
///
/// Deriving them from the old numeric name makes an interrupted migration
/// repeatable: a second run computes the same directory instead of losing the
/// already-renamed saves.
const PROFILE_NAMESPACE: Uuid = Uuid::from_u128(0x8e6f_6d6f_2e4f_4b8a_8f6d_9a6b_2f3d_1c7e);

/// Schema changes are appended here and applied in order from `PRAGMA
/// user_version`. Each statement must be safe to run after an interrupted
/// migration that created some objects but did not bump the version.
const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS preferences (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS games (
    id INTEGER PRIMARY KEY,
    profile_id TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    root TEXT NOT NULL,
    target TEXT NOT NULL,
    target_path TEXT NOT NULL UNIQUE,
    arguments TEXT NOT NULL,
    cover TEXT,
    wine_prefix TEXT
);
"#;

/// Complete library state loaded from the database.
pub(super) struct Snapshot {
    pub(super) next_id: u64,
    pub(super) preferences: Preferences,
    pub(super) games: Vec<Game>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            next_id: 1,
            preferences: Preferences::default(),
            games: Vec::new(),
        }
    }
}

impl Snapshot {
    fn validate(&self) -> io::Result<()> {
        let mut ids = HashSet::new();
        let mut profiles = HashSet::new();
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
            if Uuid::parse_str(&game.profile_id).is_err() {
                return Err(invalid("game profile ID must be a UUID"));
            }
            if game.id == 0
                || !ids.insert(game.id)
                || !profiles.insert(game.profile_id.as_str())
                || !paths.insert(game.target.path())
            {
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

/// Runs one library change in an immediate SQLite transaction.
pub(super) fn mutate<T>(
    paths: &Paths,
    change: impl FnOnce(&mut Snapshot) -> io::Result<(T, bool)>,
) -> io::Result<T> {
    mutate_inner(paths, change).map_err(io::Error::from)
}

fn mutate_inner<T>(
    paths: &Paths,
    change: impl FnOnce(&mut Snapshot) -> io::Result<(T, bool)>,
) -> StoreResult<T> {
    let mut connection = open(paths)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut snapshot = read_snapshot(&transaction)?;
    let (result, dirty) = change(&mut snapshot)?;
    if dirty {
        snapshot.validate()?;
        write_snapshot(&transaction, &snapshot)?;
    }
    transaction.commit()?;
    Ok(result)
}

/// Reads a consistent library snapshot.
pub(super) fn load(paths: &Paths) -> io::Result<Snapshot> {
    load_inner(paths).map_err(io::Error::from)
}

fn load_inner(paths: &Paths) -> StoreResult<Snapshot> {
    if !paths.database().exists() && !paths.legacy_library().exists() {
        return Ok(Snapshot::default());
    }
    let mut connection = open(paths)?;
    let transaction = connection.transaction()?;
    let snapshot = read_snapshot(&transaction)?;
    transaction.commit()?;
    Ok(snapshot)
}

/// Opens the database, applies schema migrations, and imports the old TOML
/// library once.
fn open(paths: &Paths) -> StoreResult<Connection> {
    fs::create_dir_all(paths.root())?;
    let _lock = migration_lock(paths)?;
    let mut connection = Connection::open(paths.database())?;
    connection.busy_timeout(Duration::from_secs(5))?;
    let _: String = connection.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))?;
    migrate_schema(&mut connection)?;
    import_legacy(&mut connection, paths)?;
    Ok(connection)
}

fn migration_lock(paths: &Paths) -> io::Result<std::fs::File> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(paths.root().join("library.migrate.lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn migrate_schema(connection: &mut Connection) -> StoreResult<()> {
    let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version < SCHEMA_VERSION {
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute_batch(SCHEMA)?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        transaction.commit()?;
    }
    connection.execute(
        "INSERT OR IGNORE INTO meta (key, value) VALUES ('next_id', '1')",
        [],
    )?;
    let default_preferences =
        serde_json::to_string(&Preferences::default()).map_err(io::Error::other)?;
    connection.execute(
        "INSERT OR IGNORE INTO preferences (id, json) VALUES (1, ?1)",
        [default_preferences],
    )?;
    Ok(())
}

fn read_snapshot(connection: &Connection) -> StoreResult<Snapshot> {
    let raw_preferences: String =
        connection.query_row("SELECT json FROM preferences WHERE id = 1", [], |row| {
            row.get(0)
        })?;
    let preferences = serde_json::from_str(&raw_preferences)
        .map_err(|error| invalid(&format!("invalid preferences: {error}")))?;
    let raw_next_id: String =
        connection.query_row("SELECT value FROM meta WHERE key = 'next_id'", [], |row| {
            row.get(0)
        })?;
    let next_id = raw_next_id
        .parse::<u64>()
        .map_err(|error| invalid(&format!("invalid next_id: {error}")))?;

    struct RawGame {
        id: u64,
        profile_id: String,
        title: String,
        root: String,
        target: String,
        arguments: String,
        cover: Option<String>,
        wine_prefix: Option<String>,
    }

    let mut statement = connection.prepare(
        "SELECT id, profile_id, title, root, target, arguments, cover, wine_prefix
         FROM games ORDER BY id",
    )?;
    let rows: Vec<RawGame> = statement
        .query_map([], |row| {
            Ok(RawGame {
                id: u64::try_from(row.get::<_, i64>(0)?)
                    .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, 0))?,
                profile_id: row.get(1)?,
                title: row.get(2)?,
                root: row.get(3)?,
                target: row.get(4)?,
                arguments: row.get(5)?,
                cover: row.get(6)?,
                wine_prefix: row.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;

    let mut games = Vec::with_capacity(rows.len());
    for row in rows {
        let target = serde_json::from_str(&row.target)
            .map_err(|error| invalid(&format!("invalid game target: {error}")))?;
        let arguments = serde_json::from_str(&row.arguments)
            .map_err(|error| invalid(&format!("invalid game arguments: {error}")))?;
        games.push(Game {
            id: row.id,
            profile_id: row.profile_id,
            title: row.title,
            root: PathBuf::from(row.root),
            target,
            arguments,
            cover: row.cover.map(PathBuf::from),
            wine_prefix: row.wine_prefix,
        });
    }

    let snapshot = Snapshot {
        next_id,
        preferences,
        games,
    };
    snapshot.validate()?;
    Ok(snapshot)
}

fn write_snapshot(transaction: &Transaction<'_>, snapshot: &Snapshot) -> StoreResult<()> {
    transaction.execute("DELETE FROM games", [])?;
    {
        let mut statement = transaction.prepare(
            "INSERT INTO games
             (id, profile_id, title, root, target, target_path, arguments, cover, wine_prefix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        for game in &snapshot.games {
            let target = serde_json::to_string(&game.target).map_err(io::Error::other)?;
            let target_path = game
                .target
                .path()
                .to_str()
                .ok_or_else(|| invalid("game target path is not UTF-8"))?;
            let arguments = serde_json::to_string(&game.arguments).map_err(io::Error::other)?;
            let root = game
                .root
                .to_str()
                .ok_or_else(|| invalid("game root is not UTF-8"))?;
            let cover = game
                .cover
                .as_ref()
                .map(|path| {
                    path.to_str()
                        .map(str::to_owned)
                        .ok_or_else(|| invalid("cover path is not UTF-8"))
                })
                .transpose()?;
            let id =
                i64::try_from(game.id).map_err(|_| invalid("game ID does not fit in SQLite"))?;
            statement.execute(params![
                id,
                game.profile_id,
                game.title,
                root,
                target,
                target_path,
                arguments,
                cover,
                game.wine_prefix,
            ])?;
        }
    }
    let preferences = serde_json::to_string(&snapshot.preferences).map_err(io::Error::other)?;
    transaction.execute(
        "INSERT INTO preferences (id, json) VALUES (1, ?1)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json",
        [preferences],
    )?;
    transaction.execute(
        "INSERT INTO meta (key, value) VALUES ('next_id', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [snapshot.next_id.to_string()],
    )?;
    Ok(())
}

/// Reads the 0.12 TOML snapshot once and moves profile directories to UUIDs.
fn import_legacy(connection: &mut Connection, paths: &Paths) -> StoreResult<()> {
    let imported: Option<String> = connection
        .query_row(
            "SELECT value FROM meta WHERE key = 'toml_imported'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if imported.as_deref() == Some("1") {
        return Ok(());
    }

    let legacy = paths.legacy_library();
    if !legacy.is_file() {
        connection.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('toml_imported', '1')",
            [],
        )?;
        return Ok(());
    }

    let text = fs::read_to_string(&legacy)
        .map_err(|error| invalid(&format!("cannot read legacy library: {error}")))?;
    let mut legacy_snapshot: LegacySnapshot = toml::from_str(&text)
        .map_err(|error| invalid(&format!("invalid legacy library: {error}")))?;
    if legacy_snapshot.version != 2 {
        return Err(invalid(&format!(
            "unsupported legacy library version {}; expected 2",
            legacy_snapshot.version
        ))
        .into());
    }

    let mut renames = Renames::default();
    let active_ids: HashSet<String> = legacy_snapshot
        .games
        .iter()
        .map(|game| game.id.to_string())
        .collect();
    for game in &mut legacy_snapshot.games {
        if !game.profile_id.is_empty() {
            continue;
        }
        let profile_id = migrated_profile_id("game", &game.id.to_string());
        migrate_profile(
            &paths.profiles(),
            &game.id.to_string(),
            &profile_id,
            &mut renames,
        )?;
        game.profile_id = profile_id;
    }
    migrate_orphans(paths, &active_ids, &mut renames);
    let snapshot = Snapshot {
        next_id: legacy_snapshot.next_id,
        preferences: legacy_snapshot.preferences,
        games: legacy_snapshot.games,
    };
    snapshot.validate()?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    write_snapshot(&transaction, &snapshot)?;
    transaction.execute(
        "INSERT OR REPLACE INTO meta (key, value) VALUES ('toml_imported', '1')",
        [],
    )?;
    transaction.commit()?;
    renames.commit();

    let backup = legacy.with_extension("toml.migrated");
    if !backup.exists()
        && let Err(error) = fs::rename(&legacy, &backup)
    {
        gamemanager_log::warn!(
            "could not rename the legacy library to {}: {error}",
            backup.display()
        );
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacySnapshot {
    version: u32,
    next_id: u64,
    #[serde(default)]
    preferences: Preferences,
    games: Vec<Game>,
}

/// Computes the stable UUID used for one old numeric profile name.
fn migrated_profile_id(kind: &str, name: &str) -> String {
    Uuid::new_v5(&PROFILE_NAMESPACE, format!("{kind}:{name}").as_bytes())
        .hyphenated()
        .to_string()
}

fn migrate_profile(
    profiles: &Path,
    old_name: &str,
    new_id: &str,
    renames: &mut Renames,
) -> StoreResult<()> {
    let source = profiles.join(old_name);
    let target = profiles.join(new_id);
    match fs::symlink_metadata(&source) {
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {
            if target.exists() {
                return Err(invalid(&format!(
                    "cannot migrate profile {}: {} already exists",
                    source.display(),
                    target.display()
                ))
                .into());
            }
            fs::create_dir_all(profiles)?;
            fs::rename(&source, &target)?;
            renames.push(source, target);
            Ok(())
        }
        Ok(_) => Err(invalid(&format!(
            "cannot migrate profile {}: it is not a plain directory; move it aside or repair it, then restart",
            source.display()
        ))
        .into()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Renames unlinked numeric profile directories while leaving unsafe entries
/// in place for the profiles page to show as unavailable.
fn migrate_orphans(paths: &Paths, active: &HashSet<String>, renames: &mut Renames) {
    let Ok(entries) = fs::read_dir(paths.profiles()) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.is_empty()
            || active.contains(&name)
            || name.parse::<u64>().is_err()
            || name.parse::<u64>() == Ok(0)
        {
            continue;
        }
        let profile_id = migrated_profile_id("orphan", &name);
        if let Err(error) = migrate_profile(&paths.profiles(), &name, &profile_id, renames) {
            gamemanager_log::warn!("profile migration skipped: {error}");
        }
    }
}

#[derive(Default)]
struct Renames {
    entries: Vec<(PathBuf, PathBuf)>,
    committed: bool,
}

impl Renames {
    fn push(&mut self, from: PathBuf, to: PathBuf) {
        self.entries.push((from, to));
    }

    fn commit(&mut self) {
        self.committed = true;
    }
}

impl Drop for Renames {
    fn drop(&mut self) {
        if self.committed {
            return;
        }
        for (from, to) in self.entries.iter().rev() {
            if to.exists() && !from.exists() {
                let _ = fs::rename(to, from);
            }
        }
    }
}

trait OptionalRow<T> {
    fn optional(self) -> rusqlite::Result<Option<T>>;
}

impl<T> OptionalRow<T> for rusqlite::Result<T> {
    fn optional(self) -> rusqlite::Result<Option<T>> {
        match self {
            Ok(value) => Ok(Some(value)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(error) => Err(error),
        }
    }
}
