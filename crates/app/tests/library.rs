//! Persisted library behavior exercised through the public service API.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use gamemanager_app::library::{Library, Preferences};
use gamemanager_config::LibraryView;
use gamemanager_core::{LaunchTarget, NewGame};

fn entry(root: &Path, name: &str) -> NewGame {
    let path = root.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    NewGame::from_target(name.to_owned(), LaunchTarget::Native { program: path })
}

fn executable(root: &Path, name: &str) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[test]
fn add_remove_and_preferences_use_the_database() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    let game = library
        .add(vec![entry(temp.path(), "game.sh")])
        .unwrap()
        .remove(0);
    assert!(uuid::Uuid::parse_str(&game.profile_id).is_ok());
    assert_eq!(library.list().unwrap().len(), 1);
    let connection = rusqlite::Connection::open(library.root().join("library.db")).unwrap();
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);

    let profile = library.profile(&game.profile_id);
    fs::create_dir_all(&profile).unwrap();
    let save = profile.join("save.dat");
    fs::write(&save, "saved").unwrap();
    library.remove(game.id).unwrap();
    assert_eq!(fs::read_to_string(save).unwrap(), "saved");
    assert!(game.target.path().exists());
    assert!(library.list().unwrap().is_empty());

    let preferences = Preferences {
        record_logs: false,
        library_view: LibraryView::List,
        ..Preferences::default()
    };
    library.set_preferences(preferences.clone()).unwrap();
    assert_eq!(library.preferences().unwrap(), preferences);

    let reopened = Library::new(library.root().to_path_buf());
    assert_eq!(reopened.preferences().unwrap(), preferences);
    assert_eq!(
        reopened.preferences().unwrap().library_view,
        LibraryView::List
    );
}

#[test]
fn legacy_json_preferences_default_to_cards_and_ignore_card_width() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    library.set_preferences(Preferences::default()).unwrap();
    let connection = rusqlite::Connection::open(library.root().join("library.db")).unwrap();
    connection
        .execute(
            "UPDATE preferences SET json = ?1 WHERE id = 1",
            rusqlite::params![
                r#"{"record_logs":false,"card_width":288,"theme":"github-dark","style":"fluent","view":"list"}"#
            ],
        )
        .unwrap();
    drop(connection);

    let preferences = library.preferences().unwrap();
    assert!(!preferences.record_logs);
    assert_eq!(preferences.library_view, LibraryView::Cards);
}

#[test]
fn concurrent_duplicate_imports_publish_one_record() {
    let temp = tempfile::tempdir().unwrap();
    let new = entry(temp.path(), "game.sh");
    let library = Library::new(temp.path().join("data"));
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let library = library.clone();
                let new = new.clone();
                scope.spawn(move || library.add(vec![new]).unwrap().len())
            })
            .collect();
        assert_eq!(
            handles
                .into_iter()
                .map(|h| h.join().unwrap())
                .sum::<usize>(),
            1
        );
    });
    assert_eq!(library.list().unwrap().len(), 1);
}

#[test]
fn batch_validation_is_atomic_and_a_broken_legacy_file_is_not_rewritten() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    let valid = entry(temp.path(), "game.sh");
    let mut invalid_entry = valid.clone();
    invalid_entry.title.clear();
    assert!(library.add(vec![valid.clone(), invalid_entry]).is_err());
    assert!(!library.root().exists());

    fs::create_dir_all(library.root()).unwrap();
    let legacy = library.root().join(gamemanager_config::LEGACY_LIBRARY_FILE);
    fs::write(&legacy, "broken = [").unwrap();
    assert!(library.add(vec![valid]).is_err());
    assert_eq!(fs::read_to_string(legacy).unwrap(), "broken = [");
}

#[test]
fn duplicate_imports_are_skipped_and_conflicting_updates_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    let first = entry(temp.path(), "first.sh");
    let second = entry(temp.path(), "second.sh");
    let added = library.add(vec![first.clone(), second.clone()]).unwrap();
    assert_eq!(added.len(), 2);
    assert!(library.add(vec![first.clone()]).unwrap().is_empty());
    assert!(
        library
            .update(added[1].id, first)
            .unwrap_err()
            .to_string()
            .contains("already")
    );
    assert!(library.update(999, second).is_err());
}

#[test]
fn a_legacy_toml_library_is_imported_and_profiles_become_uuids() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let games = temp.path().join("games");
    fs::create_dir_all(&games).unwrap();
    let one = executable(&games, "one.sh");
    let two = executable(&games, "two.sh");
    fs::create_dir_all(root.join("profiles/1")).unwrap();
    fs::write(root.join("profiles/1/save"), "one").unwrap();
    fs::create_dir_all(root.join("profiles/2")).unwrap();
    fs::write(root.join("profiles/2/save"), "two").unwrap();
    fs::create_dir_all(root.join("profiles/7")).unwrap();
    fs::write(root.join("profiles/7/save"), "orphan").unwrap();
    let legacy = format!(
        r#"version = 2
next_id = 3

[preferences]
record_logs = false
card_width = 288

[[games]]
id = 1
title = "One"
root = "{}"
arguments = []

[games.target]
kind = "native"
program = "{}"

[[games]]
id = 2
title = "Two"
root = "{}"
arguments = []

[games.target]
kind = "native"
program = "{}"
"#,
        games.display(),
        one.display(),
        games.display(),
        two.display()
    );
    let legacy_path = root.join(gamemanager_config::LEGACY_LIBRARY_FILE);
    fs::create_dir_all(&root).unwrap();
    fs::write(&legacy_path, &legacy).unwrap();

    let library = Library::new(root.clone());
    let games = library.list().unwrap();
    assert_eq!(games.len(), 2);
    assert!(root.join("library.db").is_file());
    assert!(!legacy_path.exists());
    assert!(legacy_path.with_extension("toml.migrated").is_file());
    assert!(!library.preferences().unwrap().record_logs);
    assert_eq!(
        library.preferences().unwrap().library_view,
        LibraryView::Cards
    );
    for game in &games {
        assert!(uuid::Uuid::parse_str(&game.profile_id).is_ok());
        let directory = root.join("profiles").join(&game.profile_id);
        assert!(directory.is_dir());
        assert!(directory.join("save").is_file());
    }
    assert!(!root.join("profiles/1").exists());
    assert!(!root.join("profiles/2").exists());
    assert!(!root.join("profiles/7").exists());

    let profiles = library.profiles(&games).unwrap();
    assert_eq!(profiles.len(), 3);
    assert_eq!(
        profiles
            .iter()
            .filter(|profile| profile.game_id.is_none())
            .count(),
        1
    );
}

#[test]
fn an_unsupported_legacy_version_is_reported_without_rewriting() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    fs::create_dir_all(&root).unwrap();
    let legacy = root.join(gamemanager_config::LEGACY_LIBRARY_FILE);
    let text = "version = 99\nnext_id = 1\ngames = []\n";
    fs::write(&legacy, text).unwrap();
    let library = Library::new(root);
    assert!(
        library
            .list()
            .unwrap_err()
            .to_string()
            .contains("unsupported legacy library version")
    );
    assert_eq!(fs::read_to_string(legacy).unwrap(), text);
}
