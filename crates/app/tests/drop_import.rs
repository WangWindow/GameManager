//! Direct path imports (drag-and-drop or a file picker) through the message API.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use gamemanager_api::{Context, Event, Message};

use gamemanager_app::Service;

fn native(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn make_package(directory: &Path) {
    fs::create_dir_all(directory).unwrap();
    fs::write(
        directory.join("package.json"),
        r#"{"name":"package","main":"index.html"}"#,
    )
    .unwrap();
    fs::write(directory.join("index.html"), "<html>Game</html>").unwrap();
}

fn import(service: &Service, paths: Vec<PathBuf>) -> (usize, usize, usize) {
    let Event::PathsImported {
        added,
        duplicates,
        skipped,
    } = service.dispatch(Message::ImportPaths(paths)).unwrap()
    else {
        panic!("path import response expected");
    };
    (added, duplicates, skipped)
}

#[test]
fn mixed_paths_import_supported_inputs_and_count_everything_else_as_skipped() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let source = temp.path().join("source");

    native(&source.join("Adventure.sh"));
    let package = source.join("Packaged");
    make_package(&package);
    fs::write(source.join("Web.html"), "<html>Game</html>").unwrap();
    fs::create_dir_all(source.join("Ordinary")).unwrap();
    fs::write(source.join("notes.txt"), "unknown").unwrap();
    let missing = source.join("missing.sh");

    let (added, duplicates, skipped) = import(
        &service,
        vec![
            source.join("Adventure.sh"),
            package,
            source.join("Web.html"),
            source.join("Ordinary"),
            source.join("notes.txt"),
            missing,
        ],
    );
    assert_eq!((added, duplicates, skipped), (3, 0, 3));

    let state = service.dispatch(Message::Snapshot).unwrap();
    let Event::Snapshot(snapshot) = state else {
        panic!("snapshot response expected");
    };
    let mut titles: Vec<_> = snapshot
        .games
        .iter()
        .map(|game| game.title.as_str())
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Adventure", "Packaged", "Web"]);
}

#[test]
fn non_utf8_paths_are_skipped_and_blank_titles_get_a_fallback() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt as _;

    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let source = temp.path().join("source");

    native(&source.join("Adventure.sh"));
    let non_utf8 = source.join(OsString::from_vec(b"Broken-\xff.sh".to_vec()));
    native(&non_utf8);
    let blank = source.join("   ");
    native(&blank);

    let (added, duplicates, skipped) =
        import(&service, vec![source.join("Adventure.sh"), non_utf8, blank]);
    assert_eq!((added, duplicates, skipped), (2, 0, 1));

    let Event::Snapshot(snapshot) = service.dispatch(Message::Snapshot).unwrap() else {
        panic!("snapshot response expected");
    };
    let mut titles: Vec<_> = snapshot
        .games
        .iter()
        .map(|game| game.title.as_str())
        .collect();
    titles.sort_unstable();
    assert_eq!(titles, ["Adventure", "Untitled game"]);
}

#[test]
fn package_directory_and_manifest_are_canonical_duplicates_and_stay_deduplicated() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let package = temp.path().join("source/Packaged");
    make_package(&package);
    let manifest = package.join("package.json");

    assert_eq!(
        import(&service, vec![package.clone(), manifest.clone()]),
        (1, 1, 0)
    );
    let Event::Snapshot(snapshot) = service.dispatch(Message::Snapshot).unwrap() else {
        panic!("snapshot response expected");
    };
    assert_eq!(snapshot.games.len(), 1);
    assert_eq!(snapshot.games[0].title, "Packaged");

    assert_eq!(import(&service, vec![package, manifest]), (0, 2, 0));
}

#[test]
fn invalid_inputs_are_skipped_while_standalone_html_imports() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let source = temp.path().join("source");

    let broken = source.join("Broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("package.json"), "not json").unwrap();
    fs::write(source.join("Page.html"), "<html>Game</html>").unwrap();

    let (added, duplicates, skipped) = import(
        &service,
        vec![
            broken.clone(),
            broken.join("package.json"),
            source.join("Page.html"),
            source.join("missing.html"),
        ],
    );
    assert_eq!((added, duplicates, skipped), (1, 0, 3));

    let Event::Snapshot(snapshot) = service.dispatch(Message::Snapshot).unwrap() else {
        panic!("snapshot response expected");
    };
    assert_eq!(snapshot.games.len(), 1);
    assert_eq!(snapshot.games[0].title, "Page");
}

#[test]
fn an_all_invalid_batch_skips_everything_without_writing_the_library() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let source = temp.path().join("source");

    let empty = source.join("Empty");
    fs::create_dir_all(&empty).unwrap();
    let broken = source.join("Broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("package.json"), "{}").unwrap();
    fs::write(source.join("notes.txt"), "unknown").unwrap();

    let (added, duplicates, skipped) = import(
        &service,
        vec![
            empty,
            broken.join("package.json"),
            source.join("notes.txt"),
            source.join("missing"),
        ],
    );
    assert_eq!((added, duplicates, skipped), (0, 0, 4));
    assert!(service.dispatch(Message::Snapshot).is_ok());
    assert!(!service.root().exists());
}

#[test]
fn storage_failures_are_reported_as_errors() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(
        data.join(gamemanager_config::LEGACY_LIBRARY_FILE),
        "broken = [",
    )
    .unwrap();
    let service = Service::new(data);
    let game = temp.path().join("Game.sh");
    native(&game);
    assert!(service.dispatch(Message::ImportPaths(vec![game])).is_err());
}
