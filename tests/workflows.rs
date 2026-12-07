//! Public CLI workflows with synthetic games and isolated application data.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

fn state(data: &Path) -> PathBuf {
    let name = data
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "root".into());
    data.with_file_name(format!("state-{name}"))
}

fn command(data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gamemanager"));
    command
        .env("XDG_DATA_HOME", data)
        .env("XDG_STATE_HOME", state(data))
        .env_remove("GAMEMANAGER_LOG")
        .env_remove("GAMEMANAGER_LOG_STDERR")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("WAYLAND_SOCKET");
    command
}

fn success(output: &Output) {
    assert!(
        output.status.success(),
        "{}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}

fn executable(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn await_text(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && !text.is_empty()
        {
            return text;
        }
        assert!(Instant::now() < deadline, "no child output at {path:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn add(data: &Path, entry: &Path) -> String {
    let output = command(data).arg("add").arg(entry).output().unwrap();
    success(&output);
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn root(data: &Path) -> PathBuf {
    data.join("io.choco.gamemanager")
}

fn snapshot(data: &Path) -> gamemanager_api::Snapshot {
    use gamemanager_api::Context as _;
    let service = gamemanager_app::Service::new(root(data));
    let gamemanager_api::Event::Snapshot(snapshot) = service
        .dispatch(gamemanager_api::Message::Snapshot)
        .unwrap()
    else {
        panic!("snapshot response expected");
    };
    *snapshot
}

fn profile_id(data: &Path, id: &str) -> String {
    snapshot(data)
        .games
        .into_iter()
        .find(|game| game.id.to_string() == id)
        .unwrap()
        .profile_id
}

fn profile_path(data: &Path, id: &str) -> PathBuf {
    snapshot(data)
        .games
        .into_iter()
        .find(|game| game.id.to_string() == id)
        .unwrap()
        .profile
}

#[test]
fn native_import_list_launch_and_remove_preserve_game_and_legacy_data() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let legacy = root(&data).join("db/app.sqlite");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(&legacy, "legacy marker").unwrap();
    let empty = command(&data).arg("list").output().unwrap();
    success(&empty);
    assert!(empty.stdout.is_empty());
    assert!(!root(&data).join("library.toml").exists());
    let game = temp.path().join("Café Game.sh");
    executable(&game, "#!/bin/sh\nprintf '%s\\n' \"$HOME\" > result\n");
    let id = add(&data, &game);
    assert!(root(&data).join("library.db").is_file());
    let listed = command(&data).arg("list").output().unwrap();
    success(&listed);
    assert_eq!(
        String::from_utf8(listed.stdout).unwrap(),
        format!("{id}\tCafé Game\n")
    );
    assert!(
        !command(&data)
            .arg("add")
            .arg(&game)
            .output()
            .unwrap()
            .status
            .success()
    );
    let launch = command(&data).args(["launch", &id]).output().unwrap();
    success(&launch);
    assert!(
        String::from_utf8_lossy(&launch.stdout).contains("exited during startup (exit code 0)")
    );
    assert_eq!(
        await_text(&temp.path().join("result")).trim(),
        profile_path(&data, &id).join("home").display().to_string()
    );
    let save = profile_path(&data, &id).join("home/save.dat");
    fs::write(&save, "progress").unwrap();
    success(&command(&data).args(["remove", &id]).output().unwrap());
    assert_eq!(fs::read_to_string(save).unwrap(), "progress");
    assert_eq!(fs::read_to_string(legacy).unwrap(), "legacy marker");
    assert!(game.is_file());
}

#[test]
fn desktop_service_protects_a_profile_after_the_launching_cli_has_exited() {
    use gamemanager_api::{Context as _, Event, Message};

    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let game = temp.path().join("game.sh");
    executable(
        &game,
        "#!/bin/sh\ni=0\nwhile [ ! -e release ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\n",
    );
    let id = add(&data, &game);
    let profile_id = profile_id(&data, &id);
    let profile = profile_path(&data, &id);
    let launch = command(&data).args(["launch", &id]).output().unwrap();
    success(&launch);
    assert!(String::from_utf8_lossy(&launch.stdout).contains("Process started"));
    let save = profile.join("save");
    fs::write(&save, "progress").unwrap();
    success(&command(&data).args(["remove", &id]).output().unwrap());

    let service = gamemanager_app::Service::new(root(&data));
    let error = service
        .dispatch(Message::RemoveOrphanProfile {
            profile_id: profile_id.clone(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("still using this profile"));
    assert_eq!(fs::read_to_string(save).unwrap(), "progress");

    fs::write(temp.path().join("release"), "").unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        match service.dispatch(Message::RemoveOrphanProfile {
            profile_id: profile_id.clone(),
        }) {
            Ok(Event::OrphanProfileRemoved { .. }) => break,
            Err(error)
                if error.to_string().contains("still using this profile")
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            result => panic!("expected profile removal after exit: {result:?}"),
        }
    }
    assert!(!profile.exists());
    assert!(game.is_file());
}

#[test]
fn corrupt_current_snapshot_is_not_overwritten() {
    let temp = tempfile::tempdir().unwrap();
    fs::create_dir_all(root(temp.path())).unwrap();
    let snapshot = root(temp.path()).join("library.toml");
    fs::write(&snapshot, "broken = [").unwrap();
    let game = temp.path().join("game.sh");
    executable(&game, "#!/bin/sh\nexit 0\n");
    assert!(
        !command(temp.path())
            .arg("add")
            .arg(game)
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(snapshot).unwrap(), "broken = [");
}

#[test]
fn external_can_handle_arbitrary_non_executable_input_without_a_shell() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let input = temp.path().join("custom input.bin");
    fs::write(&input, "unknown input").unwrap();
    let runner = temp.path().join("custom runner");
    executable(
        &runner,
        "#!/bin/sh\nprintf '%s\\n' \"$HOME\" \"$@\" > arguments\n",
    );
    let output = command(&data)
        .arg("add-external")
        .arg(&input)
        .arg(&runner)
        .args(["--", "--input", "${game_path}", "two words", "$(exit 99)"])
        .output()
        .unwrap();
    success(&output);
    let id = String::from_utf8(output.stdout).unwrap().trim().to_owned();
    let launch = command(&data).args(["launch", &id]).output().unwrap();
    success(&launch);
    assert!(
        String::from_utf8_lossy(&launch.stdout).contains("exited during startup (exit code 0)")
    );
    assert_eq!(
        await_text(&temp.path().join("arguments")),
        format!(
            "{}\n--input\n{}\ntwo words\n$(exit 99)\n",
            profile_path(&data, &id).join("home").display(),
            input.display()
        )
    );
}

#[test]
fn launcher_error_is_reported_and_its_output_stays_in_the_game_log() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let runner = temp.path().join("broken-runner");
    executable(
        &runner,
        "#!/bin/sh\nprintf 'launcher problem\\n' >&2\nexit 23\n",
    );
    let input = temp.path().join("game.bin");
    fs::write(&input, "game input").unwrap();
    let added = command(&data)
        .arg("add-external")
        .arg(&input)
        .arg(&runner)
        .output()
        .unwrap();
    success(&added);
    let id = String::from_utf8(added.stdout).unwrap();
    let id = id.trim();

    let launch = command(&data).args(["launch", id]).output().unwrap();
    assert!(!launch.status.success());
    assert!(launch.stdout.is_empty());
    let error = String::from_utf8_lossy(&launch.stderr);
    assert!(error.contains("exit code 23"), "{error}");
    assert!(error.contains("launch.log"), "{error}");
    let log = fs::read_to_string(profile_path(&data, id).join("launch.log")).unwrap();
    assert!(log.contains("launcher problem"), "{log}");
    assert!(log.contains("exit code 23"), "{log}");
}

#[test]
fn nwjs_runs_packages_manifests_and_html_with_one_shared_runtime() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let runtime = root(&data).join("runtimes/nwjs");
    executable(
        &runtime.join("nw"),
        "#!/bin/sh\nprintf '%s\\n' \"$HOME\" \"$@\" > nw-arguments\n",
    );
    fs::write(runtime.join("icudtl.dat"), "fixture").unwrap();
    fs::write(runtime.join("version"), "0.99.0").unwrap();
    let mut homes = Vec::new();
    for (name, form) in [("Package", 0), ("Manifest", 1), ("Html", 2)] {
        let source = temp.path().join(name);
        fs::create_dir(&source).unwrap();
        fs::write(source.join("index.html"), "<html>Game</html>").unwrap();
        if form != 2 {
            fs::write(
                source.join("package.json"),
                r#"{"name":"game","main":"index.html"}"#,
            )
            .unwrap();
        }
        let entry = match form {
            0 => source.clone(),
            1 => source.join("package.json"),
            _ => source.join("index.html"),
        };
        let id = add(&data, &entry);
        success(&command(&data).args(["launch", &id]).output().unwrap());
        let text = await_text(&source.join("nw-arguments"));
        assert!(text.contains(&format!(
            "--user-data-dir={}",
            profile_path(&data, &id).join("nw-user-data").display()
        )));
        homes.push(text.lines().next().unwrap().to_owned());
    }
    assert_ne!(homes[0], homes[1]);
    assert_ne!(homes[1], homes[2]);
    assert_eq!(
        fs::read_to_string(runtime.join("version")).unwrap(),
        "0.99.0"
    );
}

#[test]
fn umu_reuses_proton_and_launches_the_selected_wine_prefix() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let app = root(&data);
    let spec: toml::Value =
        toml::from_str(include_str!("../crates/config/components.toml")).unwrap();
    let python = &spec["python"];
    let interpreter = app
        .join("runtimes/python/versions")
        .join(format!(
            "cpython-{}-linux-{}-gnu",
            python["version"].as_str().unwrap(),
            std::env::consts::ARCH
        ))
        .join("bin")
        .join(python["interpreter"].as_str().unwrap());
    executable(
        &interpreter,
        r#"#!/bin/sh
case "$4" in
    *wineboot.exe)
        mkdir -p "$WINEPREFIX/drive_c"
        printf 'prefix\n' > "$WINEPREFIX/system.reg"
        ;;
    *)
        printf '%s\n' "$HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$WINEPREFIX" "$UMU_FOLDERS_PATH" "$@" > umu-environment
        ;;
esac
"#,
    );
    let umu = app.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "zipapp fixture").unwrap();
    fs::write(
        umu.join("version"),
        spec["umu"]["version"].as_str().unwrap(),
    )
    .unwrap();
    let default_wine = umu.join("wine");
    let named_wine = app.join("wine-prefixes/adventure");
    for (id, path) in [(None, &default_wine), (Some("adventure"), &named_wine)] {
        let output = command(&data).arg("wine").args(id).output().unwrap();
        success(&output);
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            path.to_str().unwrap()
        );
        assert!(path.join("system.reg").is_file());
    }
    let mut envs = Vec::new();
    for (name, prefix) in [
        ("First", None),
        ("Second", None),
        ("Third", Some("adventure")),
    ] {
        let game = temp.path().join(name).join("Game.exe");
        fs::create_dir_all(game.parent().unwrap()).unwrap();
        let mut bytes = vec![0; 68];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
        bytes[64..].copy_from_slice(b"PE\0\0");
        fs::write(&game, bytes).unwrap();
        let id = if let Some(prefix) = prefix {
            let output = command(&data)
                .args(["add", "--prefix", prefix])
                .arg(&game)
                .output()
                .unwrap();
            success(&output);
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        } else {
            add(&data, &game)
        };
        success(&command(&data).args(["launch", &id]).output().unwrap());
        let text = await_text(&game.parent().unwrap().join("umu-environment"));
        let lines: Vec<_> = text.lines().map(str::to_owned).collect();
        let profile = profile_path(&data, &id);
        for path in &lines[..3] {
            assert!(Path::new(path).starts_with(&profile));
        }
        assert_eq!(
            Path::new(&lines[3]),
            if prefix.is_some() {
                &named_wine
            } else {
                &default_wine
            }
        );
        assert_eq!(Path::new(&lines[4]), umu.join("runtime"));
        envs.push(lines);
    }
    for index in 0..3 {
        assert_ne!(envs[0][index], envs[1][index]);
    }
    assert_eq!(envs[0][3], envs[1][3]);
    assert_ne!(envs[0][3], envs[2][3]);
    assert_eq!(envs[0][4], envs[2][4]);
}

#[test]
fn scanning_and_component_inspection_do_not_import_or_initialize_storage() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    executable(&source.join("Game.sh"), "#!/bin/sh\nexit 0\n");
    let data = temp.path().join("data");
    let output = command(&data).arg("scan").arg(&source).output().unwrap();
    success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Native"));
    success(&command(&data).arg("components").output().unwrap());
    success(
        &command(&data)
            .args(["component", "remove", "nwjs"])
            .output()
            .unwrap(),
    );
    assert!(!root(&data).join("library.toml").exists());
    assert!(!root(&data).join("library.db").exists());
    assert!(!root(&data).join("runtimes").exists());
    assert!(!root(&data).join("profiles").exists());
    assert!(!state(&data).exists());
}

#[test]
fn desktop_requires_wayland_and_help_is_side_effect_free() {
    let temp = tempfile::tempdir().unwrap();
    success(&command(temp.path()).arg("--help").output().unwrap());
    assert!(!root(temp.path()).exists());
    assert!(!state(temp.path()).exists());
    let output = command(temp.path())
        .env("DISPLAY", ":99")
        .env_remove("ZED_HEADLESS")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("active Wayland session"));
    assert!(!root(temp.path()).join("library.toml").exists());
    assert!(!root(temp.path()).join("library.db").exists());
    assert!(!root(temp.path()).join("runtimes").exists());
    assert!(!state(temp.path()).exists());
}

#[test]
fn wine_preparation_without_umu_fails_and_is_logged() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let output = command(&data).arg("wine").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("UMU is not installed"));
    let log = fs::read_to_string(root(&data).join("logs/gamemanager.log")).unwrap();
    assert!(log.contains("PrepareWine failed"), "{log}");
    assert!(!root(&data).join("library.toml").exists());
    assert!(!root(&data).join("library.db").exists());
    assert!(!root(&data).join("runtimes").exists());
    assert!(!state(&data).exists());
}

#[test]
fn configured_log_level_filters_startup_records() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    success(
        &command(&data)
            .env("GAMEMANAGER_LOG", "warn")
            .arg("list")
            .output()
            .unwrap(),
    );
    let log_path = root(&data).join("logs/gamemanager.log");
    let warn_log = fs::read_to_string(&log_path).unwrap();
    assert!(!warn_log.contains("starting GameManager"), "{warn_log}");
    assert!(!state(&data).exists(), "XDG_STATE_HOME must stay untouched");

    success(
        &command(&data)
            .env("GAMEMANAGER_LOG", "debug")
            .arg("list")
            .output()
            .unwrap(),
    );
    let debug_log = fs::read_to_string(log_path).unwrap();
    assert!(debug_log.contains("request Snapshot"), "{debug_log}");
}

#[test]
fn missing_game_launch_reports_a_clean_error() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let output = command(&data).args(["launch", "999"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("game 999 not found"));
    let log = fs::read_to_string(root(&data).join("logs/gamemanager.log")).unwrap();
    assert!(log.contains("Launch failed"), "{log}");
    assert!(!state(&data).exists(), "XDG_STATE_HOME must stay untouched");
}
