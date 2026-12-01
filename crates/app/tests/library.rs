//! Persisted library behavior exercised through the public service API.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use gamemanager_app::library::{Library, Preferences, ThemePreference};
use gamemanager_core::{LaunchTarget, NewGame};

fn entry(root: &Path, name: &str) -> NewGame {
    let path = root.join(name);
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    NewGame::from_target(name.to_owned(), LaunchTarget::Native { program: path })
}

#[test]
fn reads_are_side_effect_free_and_removal_preserves_files_and_profiles() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    assert!(library.list().unwrap().is_empty());
    assert!(!library.root().exists());
    let game = library
        .add(vec![entry(temp.path(), "game.sh")])
        .unwrap()
        .remove(0);
    fs::create_dir_all(library.profile(game.id)).unwrap();
    let save = library.profile(game.id).join("save.dat");
    fs::write(&save, "saved").unwrap();
    library.remove(game.id).unwrap();
    assert_eq!(fs::read_to_string(save).unwrap(), "saved");
    assert!(game.target.path().exists());
    assert!(library.add(vec![entry(temp.path(), "game.sh")]).unwrap()[0].id > game.id);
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
fn batch_validation_is_atomic_and_corrupt_storage_is_not_replaced() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    let valid = entry(temp.path(), "game.sh");
    let mut invalid_entry = valid.clone();
    invalid_entry.title.clear();
    assert!(library.add(vec![valid.clone(), invalid_entry]).is_err());
    assert!(!library.root().exists());
    fs::create_dir_all(library.root()).unwrap();
    fs::write(
        library.root().join(gamemanager_config::LIBRARY_FILE),
        "broken = [",
    )
    .unwrap();
    assert!(library.add(vec![valid]).is_err());
    assert_eq!(
        fs::read_to_string(library.root().join(gamemanager_config::LIBRARY_FILE)).unwrap(),
        "broken = ["
    );
}

#[test]
fn orphan_profiles_are_not_reused_and_preferences_round_trip() {
    let temp = tempfile::tempdir().unwrap();
    let library = Library::new(temp.path().join("data"));
    fs::create_dir_all(library.profile(1)).unwrap();
    assert_eq!(
        library.add(vec![entry(temp.path(), "game.sh")]).unwrap()[0].id,
        2
    );
    let preferences = Preferences {
        theme: ThemePreference::NeutralDark,
        record_logs: false,
        ..Preferences::default()
    };
    library.set_preferences(preferences.clone()).unwrap();
    assert_eq!(library.preferences().unwrap(), preferences);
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
fn unsupported_snapshot_versions_are_reported_without_rewriting() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    fs::create_dir_all(&root).unwrap();
    let snapshot = root.join(gamemanager_config::LIBRARY_FILE);
    let text = "version = 99\nnext_id = 1\ngames = []\n";
    fs::write(&snapshot, text).unwrap();
    let library = Library::new(root);
    assert!(
        library
            .list()
            .unwrap_err()
            .to_string()
            .contains("unsupported library version")
    );
    assert_eq!(fs::read_to_string(snapshot).unwrap(), text);
}
