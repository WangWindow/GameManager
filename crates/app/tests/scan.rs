//! Scan traversal, target inference, and review behavior through the public API.

use std::fs;
use std::os::unix::fs as unix_fs;
use std::os::unix::fs::PermissionsExt as _;

use gamemanager_app::scan::{ReviewRow, ScanOptions, scan};
use gamemanager_core::RunnerKind;

#[test]
fn scan_skips_links_plain_html_and_exclusions_and_honors_depth() {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().join("nested/game.sh");
    fs::create_dir(game.parent().unwrap()).unwrap();
    fs::write(&game, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&game, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        temp.path().join("web.html"),
        "<html>not automatically a game</html>",
    )
    .unwrap();
    unix_fs::symlink(game.parent().unwrap(), temp.path().join("alias")).unwrap();
    let mut options = ScanOptions {
        depth: 0,
        ..ScanOptions::default()
    };
    assert!(scan(temp.path(), &options).unwrap().is_empty());
    options.depth = 1;
    assert_eq!(scan(temp.path(), &options).unwrap().len(), 1);
    options.exclude.push("nested/".into());
    assert!(scan(temp.path(), &options).unwrap().is_empty());
    options.exclude.push("[".into());
    assert!(scan(temp.path(), &options).is_err());
}

#[test]
fn exclusions_apply_to_inferred_html_and_package_entries() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("Package");
    fs::create_dir(&package).unwrap();
    fs::write(
        package.join("package.json"),
        r#"{"name":"package","main":"index.html"}"#,
    )
    .unwrap();
    let html = temp.path().join("Html");
    fs::create_dir_all(html.join("js")).unwrap();
    fs::write(html.join("js/rpg_core.js"), "").unwrap();
    fs::write(html.join("index.html"), "<html>Game</html>").unwrap();
    let mut options = ScanOptions::default();
    assert_eq!(scan(temp.path(), &options).unwrap().len(), 2);
    options.exclude.push("(^|/)index[.]html$".into());
    options.exclude.push("^Package/$".into());
    assert!(scan(temp.path(), &options).unwrap().is_empty());
    options.exclude = vec![String::new()];
    assert!(scan(temp.path(), &options).is_err());
}

#[test]
fn scan_rejects_invalid_depth_exclusions_and_non_directories() {
    let temp = tempfile::tempdir().unwrap();
    let mut options = ScanOptions {
        depth: 17,
        ..ScanOptions::default()
    };
    assert!(scan(temp.path(), &options).is_err());
    options.depth = 1;
    options.exclude = vec!["[".into()];
    assert!(scan(temp.path(), &options).is_err());

    let file = temp.path().join("file");
    fs::write(&file, "not a directory").unwrap();
    assert!(scan(&file, &ScanOptions::default()).is_err());
}

#[test]
fn preferred_runner_orders_alternatives() {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().join("Adventure");
    fs::create_dir(&game).unwrap();
    fs::write(
        game.join("package.json"),
        r#"{"name":"adventure","main":"index.html"}"#,
    )
    .unwrap();
    fs::write(game.join("index.html"), "<html>Game</html>").unwrap();
    let script = game.join("Adventure.sh");
    fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();

    let native = scan(
        temp.path(),
        &ScanOptions {
            preferred: RunnerKind::Native,
            ..ScanOptions::default()
        },
    )
    .unwrap();
    assert_eq!(native[0].entries[0].kind(), RunnerKind::Native);

    let nwjs = scan(
        temp.path(),
        &ScanOptions {
            preferred: RunnerKind::Nwjs,
            ..ScanOptions::default()
        },
    )
    .unwrap();
    assert_eq!(nwjs[0].entries[0].kind(), RunnerKind::Nwjs);
}

#[test]
fn preview_preserves_alternates_and_only_imports_user_selection() {
    let temp = tempfile::tempdir().unwrap();
    let game = temp.path().join("Adventure");
    fs::create_dir(&game).unwrap();
    fs::write(
        game.join("package.json"),
        r#"{"name":"adventure","main":"index.html"}"#,
    )
    .unwrap();
    fs::write(game.join("index.html"), "<html>Game</html>").unwrap();
    let script = game.join("Adventure.sh");
    fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o700)).unwrap();
    let candidates = scan(temp.path(), &ScanOptions::default()).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].entries.len(), 2);
    let mut rows = ReviewRow::preview(candidates, &[]);
    rows[0].entry = 1;
    let selected = ReviewRow::imports(&rows).unwrap();
    assert_eq!(selected[0].target.kind(), RunnerKind::Nwjs);
    rows[0].selected = false;
    assert!(ReviewRow::imports(&rows).unwrap().is_empty());
    assert!(!temp.path().join("library.toml").exists());
}
