//! Runner command construction and profile isolation through the public registry.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use gamemanager_core::{Game, LaunchTarget, NwjsEntry};
use gamemanager_plugin::{ExitReport, LaunchOutcome, Registry, wine_ready};
use gamemanager_sandbox::LaunchContext;

/// Linux returns ETXTBSY if a fork inherits a writable descriptor for a script
/// another test just wrote. Serializing fork/exec keeps fixtures valid without
/// hiding the startup-observation behavior, which stays parallel.
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

fn serialized_spawn(command: &mut Command) -> io::Result<Child> {
    let _guard = SPAWN_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    command.spawn()
}

fn launch(registry: &Registry, game: &Game, context: &LaunchContext) -> io::Result<LaunchOutcome> {
    registry.launch_with_spawn(game, context, serialized_spawn, Box::new(|_| {}))
}

fn launch_with_exit(
    registry: &Registry,
    game: &Game,
    context: &LaunchContext,
    on_exit: impl FnOnce(io::Result<ExitReport>) + Send + 'static,
) -> io::Result<LaunchOutcome> {
    registry.launch_with_spawn(game, context, serialized_spawn, Box::new(on_exit))
}

fn script(root: &Path, id: u64, source: &str) -> Game {
    let program = root.join(format!("game-{id}.sh"));
    fs::write(&program, source).unwrap();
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

fn native(root: &Path, id: u64) -> Game {
    script(root, id, "#!/bin/sh\nexit 0\n")
}

fn context(root: &Path, id: u64) -> LaunchContext {
    recording_context(root, id, true)
}

fn recording_context(root: &Path, id: u64, record_logs: bool) -> LaunchContext {
    LaunchContext::new(
        root.join("data"),
        root.join("data/profiles").join(id.to_string()),
        record_logs,
    )
}

fn wait_for_log(path: &Path, needle: &str) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && text.contains(needle)
        {
            return text;
        }
        assert!(Instant::now() < deadline, "no {needle:?} in {path:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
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

#[test]
fn early_failure_identifies_the_program_and_records_both_streams() {
    let temp = tempfile::tempdir().unwrap();
    let game = script(
        temp.path(),
        1,
        "#!/bin/sh\nprintf 'stdout-marker\\n'\nprintf 'stderr-marker\\n' >&2\nexit 7\n",
    );
    let context = context(temp.path(), 1);
    let error = launch(&Registry::new(), &game, &context).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("exit code 7"), "{message}");
    assert!(message.contains("game-1.sh"), "{message}");

    let log = fs::read_to_string(context.log()).unwrap();
    let prepared = log.find("[gamemanager] launch prepared").expect(&log);
    let stdout = log.find("stdout-marker").expect(&log);
    let stderr = log.find("stderr-marker").expect(&log);
    let failed = log.find("[gamemanager] startup failed pid=").expect(&log);
    // The attempt marker is written before spawn, so it cannot trail child output.
    assert!(prepared < stdout, "{log}");
    assert!(prepared < stderr, "{log}");
    assert!(stdout < failed, "{log}");
    assert!(stderr < failed, "{log}");
    assert!(log.contains("status=exit code 7"), "{log}");
}

#[test]
fn launch_records_stay_in_each_game_profile() {
    let temp = tempfile::tempdir().unwrap();
    let registry = Registry::new();
    let first = script(
        temp.path(),
        1,
        "#!/bin/sh\nprintf 'first-only\\n'\nexit 3\n",
    );
    let second = script(
        temp.path(),
        2,
        "#!/bin/sh\nprintf 'second-only\\n'\nexit 4\n",
    );
    let first_context = context(temp.path(), 1);
    let second_context = context(temp.path(), 2);
    assert!(launch(&registry, &first, &first_context).is_err());
    assert!(launch(&registry, &second, &second_context).is_err());

    let first_log = fs::read_to_string(first_context.log()).unwrap();
    let second_log = fs::read_to_string(second_context.log()).unwrap();
    assert!(first_log.contains("first-only"), "{first_log}");
    assert!(!first_log.contains("second-only"), "{first_log}");
    assert!(second_log.contains("second-only"), "{second_log}");
    assert!(!second_log.contains("first-only"), "{second_log}");
    assert!(first_log.contains("launch prepared id=1"), "{first_log}");
    assert!(second_log.contains("launch prepared id=2"), "{second_log}");
}

#[test]
fn recording_disabled_reports_the_exit_without_creating_a_log() {
    let temp = tempfile::tempdir().unwrap();
    let game = script(temp.path(), 1, "#!/bin/sh\nprintf 'discarded\\n'\nexit 5\n");
    let context = recording_context(temp.path(), 1, false);
    let error = launch(&Registry::new(), &game, &context).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("exit code 5"), "{message}");
    assert!(!context.log().exists(), "{:?}", context.log());
}

#[test]
fn clean_immediate_exit_is_reported_as_exited() {
    let temp = tempfile::tempdir().unwrap();
    let game = script(temp.path(), 1, "#!/bin/sh\nexit 0\n");
    let context = context(temp.path(), 1);
    assert_eq!(
        launch(&Registry::new(), &game, &context).unwrap(),
        LaunchOutcome::Exited {
            status: "exit code 0".into()
        }
    );
    let log = fs::read_to_string(context.log()).unwrap();
    assert!(
        log.contains("[gamemanager] process exited cleanly pid="),
        "{log}"
    );
    assert!(!log.contains("startup is not confirmed"), "{log}");
}

#[test]
fn wrapper_clean_immediate_exit_is_reported_as_exited() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("input");
    fs::write(&input, "launcher input").unwrap();
    let mut game = native(temp.path(), 1);
    game.target = LaunchTarget::External {
        program: "/bin/true".into(),
        input,
    };
    let context = context(temp.path(), 1);
    assert_eq!(
        launch(&Registry::new(), &game, &context).unwrap(),
        LaunchOutcome::Exited {
            status: "exit code 0".into()
        }
    );
}

#[test]
fn umu_wrapper_is_handed_off_while_the_launcher_runs() {
    let temp = tempfile::tempdir().unwrap();
    let data = temp.path().join("data");
    let umu = data.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "fixture").unwrap();
    fs::write(umu.join("version"), "1.4.4").unwrap();
    let marker = temp.path().join("release");
    let python = gamemanager_config::python_path(&data);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    let source = format!(
        "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\nexit 0\n",
        marker.display()
    );
    fs::write(&python, source).unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();

    let prefix = data.join("runtimes/umu/wine");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "prefix").unwrap();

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
    let context = context(temp.path(), 1);

    let outcome = launch(&Registry::new(), &game, &context).unwrap();
    assert_eq!(outcome, LaunchOutcome::HandedOff);
    let log = fs::read_to_string(context.log()).unwrap();
    assert!(log.contains("startup observation complete pid="), "{log}");
    assert!(log.contains("startup is not confirmed"), "{log}");

    fs::write(&marker, "").unwrap();
    let log = wait_for_log(&context.log(), "process exited pid=");
    assert!(log.contains("status=exit code 0"), "{log}");
}

#[test]
fn surviving_wrapper_is_handed_off_after_a_bounded_wait() {
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("release");
    // Bounded so a failed assertion or a vanished tempdir cannot leave a shell.
    let source = format!(
        "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\nexit 0\n",
        marker.display()
    );
    let mut game = script(temp.path(), 1, &source);
    let program = game.target.path().to_path_buf();
    let input = temp.path().join("input");
    fs::write(&input, "launcher input").unwrap();
    game.target = LaunchTarget::External { program, input };
    let context = context(temp.path(), 1);

    let started = Instant::now();
    let outcome = launch(&Registry::new(), &game, &context).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(outcome, LaunchOutcome::HandedOff);
    assert!(elapsed >= Duration::from_millis(900), "{elapsed:?}");
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");

    let log = fs::read_to_string(context.log()).unwrap();
    assert!(log.contains("launch start pid="), "{log}");
    assert!(log.contains("id=1"), "{log}");
    assert!(log.contains("startup observation complete pid="), "{log}");
    assert!(log.contains("startup is not confirmed"), "{log}");

    fs::write(&marker, "").unwrap();
    let log = wait_for_log(&context.log(), "process exited pid=");
    assert!(log.contains("status=exit code 0"), "{log}");
}

#[test]
fn reaper_records_a_later_nonzero_exit_with_path_and_status() {
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("fail");
    // Marker-gated and bounded: the process cannot fail before launch returns,
    // and a failed assertion cannot leave a permanent shell behind.
    let source = format!(
        "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\nexit 9\n",
        marker.display()
    );
    let game = script(temp.path(), 1, &source);
    let context = context(temp.path(), 1);

    let started = Instant::now();
    let outcome = launch(&Registry::new(), &game, &context).unwrap();
    assert_eq!(outcome, LaunchOutcome::Started);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    // The child is still waiting, so no eventual status can exist yet.
    let log = fs::read_to_string(context.log()).unwrap();
    assert!(!log.contains("process exited pid="), "{log}");
    assert!(log.contains("startup observation complete pid="), "{log}");

    fs::write(&marker, "").unwrap();
    let log = wait_for_log(&context.log(), "process exited pid=");
    assert!(log.contains("status=exit code 9"), "{log}");
    assert!(log.contains("program="), "{log}");
    assert!(log.contains("game-1.sh"), "{log}");
}

#[test]
fn clean_immediate_exit_completes_before_launch_returns() {
    let temp = tempfile::tempdir().unwrap();
    let game = native(temp.path(), 1);
    let context = context(temp.path(), 1);
    let (send, receive) = mpsc::channel();

    let outcome = launch_with_exit(&Registry::new(), &game, &context, move |exit| {
        let _ = send.send(exit);
    })
    .unwrap();
    assert_eq!(
        outcome,
        LaunchOutcome::Exited {
            status: "exit code 0".into()
        }
    );
    let exit = receive
        .recv_timeout(Duration::from_secs(1))
        .unwrap()
        .unwrap();
    assert!(exit.success);
    assert_eq!(exit.status, "exit code 0");
    assert!(receive.try_recv().is_err());

    let log = fs::read_to_string(context.log()).unwrap();
    assert!(log.contains("process exited cleanly pid="), "{log}");
}

#[test]
fn startup_failure_returns_an_error_without_completing() {
    let temp = tempfile::tempdir().unwrap();
    let game = script(temp.path(), 1, "#!/bin/sh\nexit 7\n");
    let context = context(temp.path(), 1);
    let called = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&called);

    let error = launch_with_exit(&Registry::new(), &game, &context, move |_| {
        flag.store(true, Ordering::SeqCst);
    })
    .unwrap_err();
    assert!(error.to_string().contains("exit code 7"), "{error}");
    assert!(!called.load(Ordering::SeqCst));
}

#[test]
fn background_failure_completes_once_after_the_log() {
    let temp = tempfile::tempdir().unwrap();
    let marker = temp.path().join("fail");
    let source = format!(
        "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\nexit 9\n",
        marker.display()
    );
    let game = script(temp.path(), 1, &source);
    let context = context(temp.path(), 1);
    let (send, receive) = mpsc::channel();

    let outcome = launch_with_exit(&Registry::new(), &game, &context, move |exit| {
        let _ = send.send(exit);
    })
    .unwrap();
    assert_eq!(outcome, LaunchOutcome::Started);
    assert!(receive.try_recv().is_err());

    fs::write(&marker, "").unwrap();
    let exit = receive
        .recv_timeout(Duration::from_secs(5))
        .unwrap()
        .unwrap();
    assert!(!exit.success);
    assert_eq!(exit.status, "exit code 9");
    assert!(receive.try_recv().is_err());

    let log = fs::read_to_string(context.log()).unwrap();
    assert!(log.contains("startup observation complete pid="), "{log}");
    assert!(log.contains("process exited pid="), "{log}");
    assert!(!log.contains("exited cleanly"), "{log}");
    assert!(log.contains("status=exit code 9"), "{log}");
}
