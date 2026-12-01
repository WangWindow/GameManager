//! Runner command construction and profile isolation through the public registry.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use gamemanager_core::{Game, LaunchTarget, NwjsEntry};
use gamemanager_plugin::{Registry, wine_ready};
use gamemanager_sandbox::LaunchContext;

fn native(root: &Path, id: u64) -> Game {
    let program = root.join(format!("game-{id}.sh"));
    fs::write(&program, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    Game {
        id,
        title: "Game".into(),
        root: root.into(),
        target: LaunchTarget::Native { program },
        arguments: Vec::new(),
        cover: None,
        wine_prefix: None,
    }
}

fn context(root: &Path, id: u64) -> LaunchContext {
    LaunchContext::new(
        root.join("data"),
        root.join("data/profiles").join(id.to_string()),
        true,
    )
}

fn variable(command: &Command, name: &str) -> OsString {
    command
        .get_envs()
        .find(|(key, _)| *key == OsStr::new(name))
        .unwrap()
        .1
        .unwrap()
        .to_owned()
}

fn runtime(path: &Path, version: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("nw"), "binary").unwrap();
    fs::set_permissions(path.join("nw"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(path.join("icudtl.dat"), "data").unwrap();
    fs::write(path.join("version"), version).unwrap();
}

#[test]
fn every_game_keeps_profiles_isolated_but_shares_wine_prefix() {
    let temp = tempfile::tempdir().unwrap();
    let registry = Registry::new();
    let first = registry
        .command(&native(temp.path(), 1), &context(temp.path(), 1))
        .unwrap();
    let second = registry
        .command(&native(temp.path(), 2), &context(temp.path(), 2))
        .unwrap();
    for key in ["HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "TMPDIR"] {
        assert_ne!(variable(&first, key), variable(&second, key));
        assert!(Path::new(&variable(&first, key)).starts_with(temp.path().join("data/profiles/1")));
    }
}

#[test]
fn native_and_external_create_only_common_directories() {
    let temp = tempfile::tempdir().unwrap();
    let registry = Registry::new();
    let native = native(temp.path(), 1);
    let mut external = native.clone();
    external.id = 2;
    external.target = LaunchTarget::External {
        program: "/bin/echo".into(),
        input: native.target.path().to_path_buf(),
    };
    for game in [&native, &external] {
        registry
            .command(game, &context(temp.path(), game.id))
            .unwrap();
        let profile = temp.path().join("data/profiles").join(game.id.to_string());
        let mut directories: Vec<_> = fs::read_dir(&profile)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.file_type().unwrap().is_dir())
            .map(|entry| entry.file_name())
            .collect();
        directories.sort();
        assert_eq!(directories, ["home", "tmp"]);
        assert!(fs::read_dir(profile.join("home")).unwrap().next().is_none());
        assert!(!profile.join("wine").exists());
    }
}

#[test]
fn external_accepts_non_executable_input_and_preserves_literal_arguments() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("custom data");
    fs::write(&input, "unknown").unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::External {
        program: "/bin/echo".into(),
        input: input.clone(),
    };
    game.arguments = vec![
        "--file=${game_path}".into(),
        "$(exit 99)".into(),
        "two words".into(),
    ];
    let command = Registry::new()
        .command(&game, &context(temp.path(), game.id))
        .unwrap();
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(
        args,
        [
            OsStr::new(&format!("--file={}", input.display())),
            OsStr::new("$(exit 99)"),
            OsStr::new("two words")
        ]
    );
}

#[test]
fn html_wrapper_does_not_write_to_the_game_directory() {
    let temp = tempfile::tempdir().unwrap();
    let mut game = native(temp.path(), 1);
    let html = temp.path().join("game page.html");
    fs::write(&html, "<html>Game</html>").unwrap();
    game.target = LaunchTarget::Nwjs {
        entry: NwjsEntry::Html {
            document: html.clone(),
        },
    };
    runtime(&temp.path().join("data/runtimes/nwjs"), "1.0.0");
    let context = context(temp.path(), game.id);
    Registry::new().command(&game, &context).unwrap();
    let wrapper = context.profile.join("nw-package");
    let value: serde_json::Value =
        serde_json::from_slice(&fs::read(wrapper.join("package.json")).unwrap()).unwrap();
    assert_eq!(value["main"], "game/game%20page.html");
    assert!(!temp.path().join("package.json").exists());
}

#[test]
fn nwjs_rejects_long_socket_paths_before_starting_the_runtime() {
    let temp = tempfile::tempdir().unwrap();
    let html = temp.path().join("index.html");
    fs::write(&html, "<html>Game</html>").unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::Nwjs {
        entry: NwjsEntry::Html { document: html },
    };
    let error = Registry::new()
        .command(&game, &context(&temp.path().join("é".repeat(64)), game.id))
        .unwrap_err();
    assert!(
        error.to_string().contains("shorter XDG_DATA_HOME"),
        "{error}"
    );
}

#[test]
fn missing_entry_is_checked_before_missing_umu() {
    let temp = tempfile::tempdir().unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::Umu {
        program: temp.path().join("missing.exe"),
    };
    let error = Registry::new()
        .command(&game, &context(temp.path(), game.id))
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

#[test]
fn wine_prefix_is_shared_and_must_be_prepared_before_umu_launch() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let prefix = data.join("runtimes/umu/wine");
    assert!(!wine_ready(&data));

    let umu = data.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "fixture").unwrap();
    fs::write(umu.join("version"), "1.4.4").unwrap();
    let python = gamemanager_config::python_path(&data);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    fs::write(&python, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();

    let executable = temp.path().join("Game.exe");
    let mut bytes = vec![0; 68];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
    bytes[64..].copy_from_slice(b"PE\0\0");
    fs::write(&executable, bytes).unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::Umu {
        program: executable,
    };

    let error = Registry::new()
        .command(&game, &context(temp.path(), game.id))
        .unwrap_err();
    assert!(error.to_string().contains("Wine prefix"), "{error}");
    assert!(
        error.to_string().contains("Settings > Components > UMU"),
        "{error}"
    );

    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "prefix").unwrap();
    assert!(wine_ready(&data));
    let command = Registry::new()
        .command(&game, &context(temp.path(), game.id))
        .unwrap();
    assert_eq!(PathBuf::from(variable(&command, "WINEPREFIX")), prefix);
    assert_eq!(variable(&command, "GAMEID"), "gm-1");
}

#[test]
fn umu_launch_uses_the_supplied_context_prefix_without_fallback() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let umu = data.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "fixture").unwrap();
    fs::write(umu.join("version"), "1.4.4").unwrap();
    let python = gamemanager_config::python_path(&data);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    fs::write(&python, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();

    let selected = temp.path().join("selected-prefix");
    fs::create_dir_all(selected.join("drive_c")).unwrap();
    fs::write(selected.join("system.reg"), "prefix").unwrap();

    let executable = temp.path().join("Game.exe");
    let mut bytes = vec![0; 68];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
    bytes[64..].copy_from_slice(b"PE\0\0");
    fs::write(&executable, bytes).unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::Umu {
        program: executable,
    };
    game.wine_prefix = Some("named".into());

    let context = context(temp.path(), game.id).with_wine_prefix(selected.clone());
    let command = Registry::new().command(&game, &context).unwrap();
    assert_eq!(PathBuf::from(variable(&command, "WINEPREFIX")), selected);
    assert!(!data.join("runtimes/umu/wine").exists());
}
