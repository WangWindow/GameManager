//! The message boundary is exercised exactly as the UI and CLI use it.

use std::fs;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};

use gamemanager_api::{
    Context, Event, GameDraft, LaunchOutcome, LaunchReport, Level, LibrarySort, LibraryView,
    Message, OperationProgress, RunnerKind, ScanOptions, ScanRequest, ScanSelection,
};
use gamemanager_config::Preferences;

use gamemanager_app::Service;

fn executable(path: &std::path::Path) {
    script(path, "#!/bin/sh\nexit 0\n");
}

fn script(path: &std::path::Path, source: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn windows_executable(path: &std::path::Path) {
    let mut bytes = vec![0; 68];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
    bytes[64..].copy_from_slice(b"PE\0\0");
    fs::write(path, bytes).unwrap();
}

fn fake_umu(root: &std::path::Path, launcher: &str) {
    let umu = root.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "fixture").unwrap();
    fs::write(umu.join("version"), "1.4.4").unwrap();
    script(&gamemanager_config::python_path(root), launcher);
}

fn draft(path: &std::path::Path) -> GameDraft {
    GameDraft {
        title: "Test Game".into(),
        root: None,
        entry: path.to_path_buf(),
        runner: RunnerKind::Native,
        explicit_runner: false,
        command: None,
        arguments: vec!["--flag".into()],
        cover: None,
        wine_prefix: None,
    }
}

fn snapshot(service: &Service) -> gamemanager_api::Snapshot {
    let Event::Snapshot(snapshot) = service.dispatch(Message::Snapshot).unwrap() else {
        panic!("snapshot response expected");
    };
    *snapshot
}

fn profile_path(service: &Service, id: u64) -> std::path::PathBuf {
    snapshot(service)
        .games
        .iter()
        .find(|game| game.id == id)
        .unwrap()
        .profile
        .clone()
}

#[test]
fn add_update_remove_cross_the_message_boundary() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let path = temp.path().join("Game.sh");
    executable(&path);

    let Event::GameSaved { id } = service.dispatch(Message::AddGame(draft(&path))).unwrap() else {
        panic!("save response expected");
    };
    let state = snapshot(&service);
    assert_eq!(state.games.len(), 1);
    assert_eq!(state.games[0].id, id);
    assert_eq!(state.games[0].runner, RunnerKind::Native);
    assert_eq!(state.games[0].arguments, ["--flag"]);
    assert!(uuid::Uuid::parse_str(&state.games[0].profile_id).is_ok());
    assert_eq!(state.games[0].profile, profile_path(&service, id));

    let mut edit = draft(&path);
    edit.title = "Renamed".into();
    edit.explicit_runner = true;
    service
        .dispatch(Message::UpdateGame { id, draft: edit })
        .unwrap();
    assert_eq!(snapshot(&service).games[0].title, "Renamed");

    service.dispatch(Message::RemoveGame { id }).unwrap();
    assert!(snapshot(&service).games.is_empty());
    assert!(path.exists());
}

#[test]
fn scan_preview_imports_only_selected_candidates_and_marks_duplicates() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    executable(&source.join("Adventure.sh"));
    let service = Service::new(temp.path().join("data"));
    let Event::Scanned(candidates) = service
        .dispatch(Message::Scan(ScanRequest {
            directory: source.clone(),
            options: ScanOptions::default(),
        }))
        .unwrap()
    else {
        panic!("scan response expected");
    };
    assert_eq!(candidates.len(), 1);
    assert!(!candidates[0].duplicate);
    let selection = ScanSelection {
        candidate: candidates[0].clone(),
        entry: 0,
    };
    let Event::Imported { count } = service.dispatch(Message::Import(vec![selection])).unwrap()
    else {
        panic!("import response expected");
    };
    assert_eq!(count, 1);

    let Event::Scanned(candidates) = service
        .dispatch(Message::Scan(ScanRequest {
            directory: source,
            options: ScanOptions::default(),
        }))
        .unwrap()
    else {
        panic!("scan response expected");
    };
    assert!(candidates[0].duplicate);
}

#[test]
fn preferences_and_errors_round_trip() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let preferences = Preferences {
        record_logs: false,
        sort: LibrarySort::Runner,
        library_view: LibraryView::List,
        language: gamemanager_api::Language::Chinese,
        log_level: Level::Debug,
        custom_title_bar: true,
        scan: ScanOptions {
            depth: 2,
            exclude: vec!["ignored/".into()],
            preferred: RunnerKind::Nwjs,
        },
    };
    let Event::PreferencesSaved(saved) = service
        .dispatch(Message::SavePreferences(preferences.clone()))
        .unwrap()
    else {
        panic!("preference response expected");
    };
    assert_eq!(saved, preferences);
    assert_eq!(snapshot(&service).preferences, preferences);

    let path = temp.path().join("Game.sh");
    executable(&path);
    let mut invalid = draft(&path);
    invalid.title.clear();
    let error = service.dispatch(Message::AddGame(invalid)).unwrap_err();
    assert!(
        error.to_string().contains("title cannot be empty"),
        "{error}"
    );
}

#[test]
fn component_status_is_part_of_the_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let state = snapshot(&service);
    assert_eq!(state.components.len(), 2);
    for component in state.components {
        assert!(component.version.is_none());
        assert!(component.directory.starts_with(temp.path().join("data")));
    }
    assert_eq!(
        state.wine.directory,
        temp.path().join("data/runtimes/umu/wine")
    );
    assert!(!state.wine.ready);
    assert!(state.wine_list.is_empty());
    assert!(!state.python.ready);
    assert_eq!(
        state.python.interpreter,
        gamemanager_config::python_path(service.root())
    );
}

#[test]
fn umu_games_need_setup_until_the_shared_wine_prefix_exists() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    fake_umu(&root, "#!/bin/sh\nexit 0\n");

    let game = temp.path().join("Game.exe");
    windows_executable(&game);

    let service = Service::new(root.clone());
    let mut draft = draft(&game);
    draft.runner = RunnerKind::Umu;
    draft.explicit_runner = true;
    service.dispatch(Message::AddGame(draft)).unwrap();
    assert!(snapshot(&service).games[0].needs_setup);
    assert!(!snapshot(&service).wine.ready);

    fs::create_dir_all(root.join("runtimes/umu/wine/drive_c")).unwrap();
    fs::write(root.join("runtimes/umu/wine/system.reg"), "prefix").unwrap();
    assert!(!snapshot(&service).games[0].needs_setup);
    assert!(snapshot(&service).wine.ready);
}

#[test]
fn named_prefix_selection_persists_and_controls_launch() {
    use gamemanager_api::{Component, ComponentAction};

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    fake_umu(
        &root,
        r#"#!/bin/sh
case "$4" in
    wineboot|*wineboot.exe|createprefix)
        mkdir -p "$WINEPREFIX/drive_c"
        test -f "$WINEPREFIX/system.reg" || printf 'ready\n' > "$WINEPREFIX/system.reg"
        ;;
    winecfg|*winecfg.exe)
        printf '%s\n' "$WINEPREFIX" > "$WINEPREFIX/configured"
        ;;
    *)
        printf '%s\n%s\n' "$WINEPREFIX" "$4" > "$WINEPREFIX/started"
        ;;
esac
"#,
    );
    let service = Service::new(root.clone());
    assert!(matches!(
        service.dispatch(Message::InstallPython).unwrap(),
        Event::PythonInstalled(python) if python.ready
    ));
    assert!(
        service
            .dispatch(Message::PrepareWinePrefix {
                id: "../escape".into()
            })
            .is_err()
    );
    let id = "adventure";
    let prepare = || Message::PrepareWinePrefix { id: id.into() };
    let mut progress = Vec::new();
    let Event::WinePrefixPrepared(prefix) = service
        .dispatch_with_progress(prepare(), &mut |update| progress.push(update))
        .unwrap()
    else {
        panic!("prefix response expected");
    };
    assert!(matches!(
        progress.first(),
        Some(OperationProgress::Working { .. })
    ));
    assert!(prefix.ready);
    assert_eq!(prefix.directory, root.join("wine-prefixes/adventure"));

    let native = temp.path().join("Game.sh");
    executable(&native);
    let mut native_draft = draft(&native);
    native_draft.wine_prefix = Some(id.into());
    assert!(service.dispatch(Message::AddGame(native_draft)).is_err());

    let src = temp.path().join("Adventure.exe");
    windows_executable(&src);
    let mut draft = draft(&src);
    draft.wine_prefix = Some("missing".into());
    assert!(service.dispatch(Message::AddGame(draft.clone())).is_err());
    draft.wine_prefix = Some(id.into());
    let Event::GameSaved { id: game_id } =
        service.dispatch(Message::AddGame(draft.clone())).unwrap()
    else {
        panic!("save response expected");
    };

    let service = Service::new(root.clone());
    let state = snapshot(&service);
    assert_eq!(state.games[0].wine_prefix.as_deref(), Some(id));
    assert!(!state.games[0].needs_setup);
    assert!(!state.wine.ready);
    assert!(!state.wine.directory.exists());
    assert_eq!(state.wine_list.len(), 1);
    service.launch(game_id, None).unwrap();
    assert_eq!(
        wait_for_text(&prefix.directory.join("started")),
        format!("{}\n{}\n", prefix.directory.display(), src.display())
    );

    assert!(matches!(
        service
            .dispatch(Message::RunWineTool {
                id: Some(id.into()),
                program: None
            })
            .unwrap(),
        Event::WineToolStarted
    ));
    assert_eq!(
        wait_for_text(&prefix.directory.join("configured")).trim(),
        prefix.directory.to_str().unwrap()
    );
    let installer = temp.path().join("Installer with spaces.exe");
    windows_executable(&installer);
    fs::remove_file(prefix.directory.join("started")).unwrap();
    service
        .dispatch(Message::RunWineTool {
            id: Some(id.into()),
            program: Some(installer.clone()),
        })
        .unwrap();
    assert_eq!(
        wait_for_text(&prefix.directory.join("started")),
        format!("{}\n{}\n", prefix.directory.display(), installer.display())
    );
    fs::remove_file(prefix.directory.join("system.reg")).unwrap();
    assert!(snapshot(&service).games[0].needs_setup);
    assert!(service.launch(game_id, None).is_err());
    service.dispatch(prepare()).unwrap();
    assert!(!snapshot(&service).games[0].needs_setup);

    service.dispatch(Message::PrepareWine).unwrap();
    draft.wine_prefix = None;
    service
        .dispatch(Message::UpdateGame { id: game_id, draft })
        .unwrap();
    let state = snapshot(&service);
    assert!(state.games[0].wine_prefix.is_none());
    assert!(!state.games[0].needs_setup);
    service
        .dispatch(Message::Component {
            component: Component::Umu,
            action: ComponentAction::Remove,
        })
        .unwrap();
    let state = snapshot(&service);
    assert!(state.wine.ready && state.wine_list[0].ready);
    assert!(state.games[0].needs_setup);
}

fn wait_for_text(path: &std::path::Path) -> String {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && !text.is_empty()
        {
            return text;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no output at {path:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn launch_starts_a_native_game_inside_its_profile() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Game.sh");
    executable(&path);
    fs::write(&path, "#!/bin/sh\nprintf '%s\\n' \"$HOME\" > launched\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();

    let service = Service::new(temp.path().join("data"));
    let Event::GameSaved { id } = service.dispatch(Message::AddGame(draft(&path))).unwrap() else {
        panic!("save response expected");
    };
    let LaunchReport {
        title,
        outcome,
        log,
    } = service.launch(id, None).unwrap();
    assert_eq!(title, "Test Game");
    assert_eq!(
        outcome,
        LaunchOutcome::Exited {
            status: "exit code 0".into()
        }
    );
    assert!(log.is_some_and(|path| path.is_file()));
    assert_eq!(
        wait_for_text(&temp.path().join("launched")).trim(),
        profile_path(&service, id)
            .join("home")
            .display()
            .to_string()
    );
}

#[test]
fn moved_entry_reports_the_path_and_can_be_relocated_without_replacing_its_profile() {
    let temp = tempfile::tempdir().unwrap();
    let original = temp.path().join("old/game.sh");
    executable(&original);
    let service = Service::new(temp.path().join("data"));
    let Event::GameSaved { id } = service
        .dispatch(Message::AddGame(draft(&original)))
        .unwrap()
    else {
        panic!("save response expected");
    };
    let moved = temp.path().join("new/game.sh");
    fs::create_dir(moved.parent().unwrap()).unwrap();
    fs::rename(&original, &moved).unwrap();

    let error = service.launch(id, None).unwrap_err();
    assert_eq!(error.missing_entry.as_deref(), Some(original.as_path()));
    assert!(error.message.contains(original.to_str().unwrap()));
    let log = error.log.unwrap();
    let profile = profile_path(&service, id);
    assert_eq!(log, profile.join("launch.log"));
    let recorded = fs::read_to_string(&log).unwrap();
    assert!(recorded.contains(original.to_str().unwrap()));
    service
        .dispatch(Message::SavePreferences(Preferences {
            record_logs: false,
            ..Preferences::default()
        }))
        .unwrap();
    assert!(service.launch(id, None).unwrap_err().log.is_none());
    assert_eq!(fs::read_to_string(log).unwrap(), recorded);
    let save = profile.join("save");
    fs::write(&save, "state").unwrap();

    let Event::GameSaved { id: updated } = service
        .dispatch(Message::UpdateGame {
            id,
            draft: draft(&moved),
        })
        .unwrap()
    else {
        panic!("save response expected");
    };
    assert_eq!(id, updated);
    assert!(matches!(
        service.launch(id, None).unwrap().outcome,
        LaunchOutcome::Exited { .. }
    ));
    assert_eq!(fs::read_to_string(save).unwrap(), "state");
}

#[test]
fn umu_launcher_failure_after_handoff_reaches_the_exit_callback() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let marker = temp.path().join("fail");
    // Marker-gated and bounded: the launcher survives the startup grace, then
    // fails, and a failed assertion cannot leave a permanent shell behind.
    fake_umu(
        &root,
        &format!(
            "#!/bin/sh\ni=0\nwhile [ ! -e '{}' ] && [ \"$i\" -lt 200 ]; do\n  sleep 0.05\n  i=$((i+1))\ndone\nexit 9\n",
            marker.display()
        ),
    );
    fs::create_dir_all(root.join("runtimes/umu/wine/drive_c")).unwrap();
    fs::write(root.join("runtimes/umu/wine/system.reg"), "prefix").unwrap();
    let program = temp.path().join("Game.exe");
    windows_executable(&program);

    let service = Service::new(root.clone());
    let mut game = draft(&program);
    game.runner = RunnerKind::Umu;
    game.explicit_runner = true;
    let Event::GameSaved { id } = service.dispatch(Message::AddGame(game)).unwrap() else {
        panic!("save response expected");
    };

    let (send, receive) = std::sync::mpsc::channel();
    let started = std::time::Instant::now();
    let LaunchReport { outcome, .. } = service
        .launch(
            id,
            Some(Box::new(move |exit| {
                let _ = send.send(exit);
            })),
        )
        .unwrap();
    assert_eq!(outcome, LaunchOutcome::HandedOff);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    // A surviving launcher has no final status yet.
    assert!(receive.try_recv().is_err());

    fs::write(&marker, "").unwrap();
    let exit = receive
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("exit callback timed out")
        .unwrap();
    assert!(!exit.success);
    assert_eq!(exit.status, "exit code 9");
    assert!(receive.try_recv().is_err());

    let log = fs::read_to_string(profile_path(&service, id).join("launch.log")).unwrap();
    assert!(log.contains("startup observation complete"), "{log}");
    assert!(log.contains("process exited"), "{log}");
    assert!(!log.contains("exited cleanly"), "{log}");
    assert!(log.contains("status=exit code 9"), "{log}");
}

#[test]
fn duplicate_imports_missing_ids_and_invalid_scan_inputs_are_errors() {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("source");
    executable(&source.join("Game.sh"));
    let service = Service::new(temp.path().join("data"));
    let draft = draft(&source.join("Game.sh"));
    service.dispatch(Message::AddGame(draft.clone())).unwrap();
    let error = service.dispatch(Message::AddGame(draft)).unwrap_err();
    assert!(error.to_string().contains("already"), "{error}");

    let error = service
        .dispatch(Message::RemoveGame { id: 999 })
        .unwrap_err();
    assert!(error.to_string().contains("not found"), "{error}");

    let error = service
        .dispatch(Message::Scan(ScanRequest {
            directory: source.clone(),
            options: ScanOptions {
                depth: 17,
                ..ScanOptions::default()
            },
        }))
        .unwrap_err();
    assert!(error.to_string().contains("depth"), "{error}");

    let Event::Scanned(candidates) = service
        .dispatch(Message::Scan(ScanRequest {
            directory: source,
            options: ScanOptions::default(),
        }))
        .unwrap()
    else {
        panic!("scan response expected");
    };
    let mut selection = ScanSelection {
        candidate: candidates[0].clone(),
        entry: 0,
    };
    selection.entry = 99;
    let error = service
        .dispatch(Message::Import(vec![selection]))
        .unwrap_err();
    assert!(
        error.to_string().contains("invalid scan selection"),
        "{error}"
    );

    let Event::Imported { count } = service.dispatch(Message::Import(Vec::new())).unwrap() else {
        panic!("import response expected");
    };
    assert_eq!(count, 0);
}

#[test]
fn snapshot_exposes_the_log_path_and_persisted_log_level() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    assert_eq!(service.log_level().unwrap(), Level::Info);
    let state = snapshot(&service);
    assert!(state.log_path.ends_with("logs/gamemanager.log"));
    assert_eq!(state.preferences.log_level, Level::Info);
}

#[test]
fn wine_preparation_and_component_removal_cross_the_error_boundary() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let error = service.dispatch(Message::PrepareWine).unwrap_err();
    assert!(
        error.to_string().contains("UMU is not installed"),
        "{error}"
    );

    let Event::ComponentChanged(status) = service
        .dispatch(Message::Component {
            component: gamemanager_api::Component::Nwjs,
            action: gamemanager_api::ComponentAction::Remove,
        })
        .unwrap()
    else {
        panic!("component response expected");
    };
    assert!(status.version.is_none());
    assert!(!temp.path().join("data").exists());
}

#[test]
fn unused_profiles_are_listed_and_deleted_only_explicitly() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let path = temp.path().join("Game.sh");
    executable(&path);
    let Event::GameSaved { id } = service.dispatch(Message::AddGame(draft(&path))).unwrap() else {
        panic!("save response expected");
    };
    let profile_id = snapshot(&service)
        .games
        .iter()
        .find(|game| game.id == id)
        .unwrap()
        .profile_id
        .clone();
    let profile = service.root().join("profiles").join(&profile_id);
    fs::create_dir_all(profile.join("home")).unwrap();
    fs::write(profile.join("save.txt"), "progress").unwrap();

    let Event::ProfilesListed(profiles) = service.dispatch(Message::ListProfiles).unwrap() else {
        panic!("profile list response expected");
    };
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].profile_id, profile_id);
    assert_eq!(profiles[0].game_id, Some(id));
    assert_eq!(profiles[0].directory, profile);
    assert_eq!(profiles[0].game_title.as_deref(), Some("Test Game"));
    assert_eq!(profiles[0].bytes, Some(8));
    assert!(profiles[0].exists);

    assert!(
        service
            .dispatch(Message::RemoveOrphanProfile {
                profile_id: profile_id.clone()
            })
            .is_err()
    );
    assert!(profile.join("save.txt").is_file());

    service.dispatch(Message::RemoveGame { id }).unwrap();
    let outside = temp.path().join("outside-profile");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(service.root().join("profiles/not-a-number")).unwrap();
    std::os::unix::fs::symlink(&outside, service.root().join("profiles/99")).unwrap();
    let Event::ProfilesListed(profiles) = service.dispatch(Message::ListProfiles).unwrap() else {
        panic!("profile list response expected");
    };
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].profile_id, profile_id);
    assert_eq!(profiles[0].game_id, None);
    assert_eq!(profiles[0].directory, profile);
    assert_eq!(profiles[0].game_title, None);
    assert!(profiles[0].exists);

    assert!(matches!(
        service
            .dispatch(Message::RemoveOrphanProfile {
                profile_id: profile_id.clone()
            })
            .unwrap(),
        Event::OrphanProfileRemoved { .. }
    ));
    assert!(!profile.exists());
    let Event::ProfilesListed(profiles) = service.dispatch(Message::ListProfiles).unwrap() else {
        panic!("profile list response expected");
    };
    assert!(profiles.is_empty());
}

#[test]
fn clearing_the_diagnostic_log_is_an_explicit_message() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    assert!(matches!(
        service.dispatch(Message::ClearLog).unwrap(),
        Event::LogCleared
    ));
}

fn nwjs_package(root: &std::path::Path, manifest: &str) {
    fs::create_dir_all(root).unwrap();
    fs::write(root.join("package.json"), manifest).unwrap();
    fs::write(root.join("index.html"), "<html>Game</html>").unwrap();
}

fn nwjs_draft(entry: &std::path::Path) -> GameDraft {
    GameDraft {
        title: "Package Game".into(),
        root: None,
        entry: entry.to_path_buf(),
        runner: RunnerKind::Nwjs,
        explicit_runner: true,
        command: None,
        arguments: Vec::new(),
        cover: None,
        wine_prefix: None,
    }
}

#[test]
fn nwjs_entry_type_is_inferred_from_the_selected_path() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package.html");
    nwjs_package(&package, r#"{"name":"game","main":"index.html"}"#);
    let standalone = temp.path().join("standalone.html");
    fs::write(&standalone, "<html>Game</html>").unwrap();

    for explicit_runner in [false, true] {
        for (input, expected) in [
            (package.clone(), &package),
            (package.join("package.json"), &package),
            (standalone.clone(), &standalone),
        ] {
            let data = tempfile::tempdir().unwrap();
            let service = Service::new(data.path().to_path_buf());
            let mut draft = nwjs_draft(&input);
            draft.explicit_runner = explicit_runner;
            service.dispatch(Message::AddGame(draft)).unwrap();

            let state = snapshot(&service);
            assert_eq!(state.games[0].runner, RunnerKind::Nwjs);
            assert_eq!(state.games[0].entry, fs::canonicalize(expected).unwrap());
        }
    }
}

#[test]
fn package_icon_is_used_for_nwjs_package_targets() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    nwjs_package(
        &package,
        r#"{"name":"game","main":"index.html","icon":"art/banner.png"}"#,
    );
    fs::create_dir_all(package.join("art")).unwrap();
    fs::write(package.join("art/banner.png"), "png").unwrap();

    let service = Service::new(temp.path().join("data"));
    service
        .dispatch(Message::AddGame(nwjs_draft(&package)))
        .unwrap();
    assert_eq!(
        snapshot(&service).games[0].cover_image,
        Some(fs::canonicalize(package.join("art/banner.png")).unwrap())
    );
}

#[test]
fn package_icon_paths_cannot_escape_the_package_root() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    nwjs_package(
        &package,
        r#"{"name":"game","main":"index.html","icon":"../outside.png"}"#,
    );
    fs::write(temp.path().join("outside.png"), "png").unwrap();

    let service = Service::new(temp.path().join("data"));
    service
        .dispatch(Message::AddGame(nwjs_draft(&package)))
        .unwrap();
    assert_eq!(snapshot(&service).games[0].cover_image, None);
}

#[test]
fn configured_fallback_finds_icon_and_asset_cover_directories() {
    let temp = tempfile::tempdir().unwrap();
    let icons = temp.path().join("icons-game");
    executable(&icons.join("Game.sh"));
    fs::create_dir_all(icons.join("icons")).unwrap();
    fs::write(icons.join("icons/icon.png"), "png").unwrap();

    let assets = temp.path().join("assets-game");
    executable(&assets.join("Game.sh"));
    fs::create_dir_all(assets.join("assets")).unwrap();
    fs::write(assets.join("assets/cover.webp"), "webp").unwrap();

    let service = Service::new(temp.path().join("data"));
    let mut icons_draft = draft(&icons.join("Game.sh"));
    icons_draft.title = "Icons".into();
    service.dispatch(Message::AddGame(icons_draft)).unwrap();
    let mut assets_draft = draft(&assets.join("Game.sh"));
    assets_draft.title = "Assets".into();
    service.dispatch(Message::AddGame(assets_draft)).unwrap();

    let state = snapshot(&service);
    assert_eq!(
        state.games[0].cover_image,
        Some(fs::canonicalize(icons.join("icons/icon.png")).unwrap())
    );
    assert_eq!(
        state.games[1].cover_image,
        Some(fs::canonicalize(assets.join("assets/cover.webp")).unwrap())
    );
}

#[test]
fn explicit_cover_wins_over_package_icon_and_fallback() {
    let temp = tempfile::tempdir().unwrap();
    let package = temp.path().join("package");
    nwjs_package(
        &package,
        r#"{"name":"game","main":"index.html","icon":"art/banner.png"}"#,
    );
    fs::create_dir_all(package.join("art")).unwrap();
    fs::write(package.join("art/banner.png"), "png").unwrap();
    fs::write(package.join("cover.png"), "png").unwrap();
    let chosen = temp.path().join("chosen.png");
    fs::write(&chosen, "png").unwrap();

    let service = Service::new(temp.path().join("data"));
    let mut game = nwjs_draft(&package);
    game.cover = Some(chosen.clone());
    service.dispatch(Message::AddGame(game)).unwrap();
    assert_eq!(
        snapshot(&service).games[0].cover_image,
        Some(fs::canonicalize(&chosen).unwrap())
    );
}

#[test]
fn an_explicit_windows_executable_cover_uses_its_embedded_icon() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("game");
    fs::create_dir(&root).unwrap();
    let entry = root.join("Game.sh");
    executable(&entry);
    let source = root.join("IconSource.exe");
    fs::write(&source, include_bytes!("fixtures/icon-resource.exe")).unwrap();

    let service = Service::new(temp.path().join("data"));
    let mut game = draft(&entry);
    game.cover = Some(source.clone());
    service.dispatch(Message::AddGame(game)).unwrap();

    let snapshot = snapshot(&service);
    let cover = snapshot.games[0].cover_image.clone().unwrap();
    assert_ne!(cover, source);
    assert_eq!(
        cover.parent(),
        Some(service.root().join("cache/exe-icons").as_path())
    );
    let ico = fs::read(&cover).unwrap();
    assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
}

#[test]
fn an_unsupported_explicit_cover_falls_back_to_discovery() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("game");
    fs::create_dir(&root).unwrap();
    let entry = root.join("Game.sh");
    executable(&entry);
    let fallback = root.join("cover.png");
    fs::write(&fallback, "cover").unwrap();
    let note = root.join("notes.txt");
    fs::write(&note, "not an image").unwrap();

    let service = Service::new(temp.path().join("data"));
    let mut game = draft(&entry);
    game.cover = Some(note);
    service.dispatch(Message::AddGame(game)).unwrap();

    assert_eq!(
        snapshot(&service).games[0].cover_image,
        Some(fs::canonicalize(fallback).unwrap())
    );
}

#[test]
fn embedded_windows_icons_are_last_resort_covers_and_follow_exe_updates() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("game");
    fs::create_dir(&root).unwrap();
    let program = root.join("Game.exe");
    let mut exe = include_bytes!("fixtures/icon-resource.exe").to_vec();
    fs::write(&program, &exe).unwrap();
    let common = root.join("cover.png");
    let chosen = temp.path().join("chosen.png");
    fs::write(&common, "common cover").unwrap();
    fs::write(&chosen, "chosen cover").unwrap();

    let service = Service::new(temp.path().join("data"));
    let mut game = draft(&program);
    game.cover = Some(chosen.clone());
    service.dispatch(Message::AddGame(game)).unwrap();
    let cache = service.root().join("cache/exe-icons");
    assert_eq!(
        snapshot(&service).games[0].cover_image,
        Some(fs::canonicalize(&chosen).unwrap())
    );
    fs::remove_file(chosen).unwrap();
    assert_eq!(
        snapshot(&service).games[0].cover_image,
        Some(fs::canonicalize(&common).unwrap())
    );
    assert!(!cache.exists());

    fs::remove_file(common).unwrap();
    let icon = snapshot(&service).games[0].cover_image.clone().unwrap();
    assert_eq!(icon.parent(), Some(cache.as_path()));
    let ico = fs::read(&icon).unwrap();
    assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
    assert_eq!(&ico[22..30], b"\x89PNG\r\n\x1a\n");
    let inode = fs::metadata(&icon).unwrap().ino();
    assert_eq!(snapshot(&service).games[0].cover_image, Some(icon.clone()));
    assert_eq!(fs::metadata(&icon).unwrap().ino(), inode);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);

    exe.push(0);
    fs::write(&program, exe).unwrap();
    let updated = snapshot(&service).games[0].cover_image.clone().unwrap();
    assert_ne!(updated, icon);
    assert_eq!(fs::read(updated).unwrap(), ico);

    windows_executable(&program);
    assert_eq!(snapshot(&service).games[0].cover_image, None);
}

#[test]
fn named_prefix_deletion_rejects_references_and_removes_idle_prefixes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let prefix = root.join("wine-prefixes/adventure");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "prefix").unwrap();
    let program = temp.path().join("Game.exe");
    windows_executable(&program);
    let service = Service::new(root.clone());
    let mut game = draft(&program);
    game.runner = RunnerKind::Umu;
    game.explicit_runner = true;
    game.wine_prefix = Some("adventure".into());
    let Event::GameSaved { id } = service.dispatch(Message::AddGame(game.clone())).unwrap() else {
        panic!("save response expected");
    };

    let error = service
        .dispatch(Message::RemoveWinePrefix {
            id: "adventure".into(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("assigned"), "{error}");
    assert!(prefix.exists());

    game.wine_prefix = None;
    service
        .dispatch(Message::UpdateGame { id, draft: game })
        .unwrap();
    let Event::WinePrefixRemoved { id: removed } = service
        .dispatch(Message::RemoveWinePrefix {
            id: "adventure".into(),
        })
        .unwrap()
    else {
        panic!("prefix removal response expected");
    };
    assert_eq!(removed, "adventure");
    assert!(!prefix.exists());
}

#[test]
fn a_running_wine_tool_blocks_prefix_deletion() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let prefix = root.join("wine-prefixes/alpha");
    fs::create_dir_all(prefix.join("drive_c")).unwrap();
    fs::write(prefix.join("system.reg"), "prefix").unwrap();
    fake_umu(
        &root,
        r#"#!/bin/sh
: > "$WINEPREFIX/tool-started"
printf '%s\n' "$$" > "$WINEPREFIX/tool-pid"
while [ ! -e "$WINEPREFIX/tool-release" ]; do
  sleep 0.05
done
"#,
    );
    let service = Service::new(root.clone());
    let Event::WineToolStarted = service
        .dispatch(Message::RunWineTool {
            id: Some("alpha".into()),
            program: None,
        })
        .unwrap()
    else {
        panic!("tool response expected");
    };
    let marker = prefix.join("tool-started");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !marker.exists() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(marker.exists());

    let error = service
        .dispatch(Message::RemoveWinePrefix { id: "alpha".into() })
        .unwrap_err();
    assert!(error.to_string().contains("in use"), "{error}");
    assert!(prefix.exists());

    let pid: i32 = fs::read_to_string(prefix.join("tool-pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    fs::write(prefix.join("tool-release"), "").unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::path::Path::new(&format!("/proc/{pid}")).exists()
        && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());

    service
        .dispatch(Message::RemoveWinePrefix { id: "alpha".into() })
        .unwrap();
    assert!(!prefix.exists());
}
