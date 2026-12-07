//! Unified active/unlinked profile listing and guarded deletion through the API.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use gamemanager_api::{Context, Event, GameDraft, Message, ProfileSummary, RunnerKind};
use uuid::Uuid;

use gamemanager_app::Service;

fn game(path: &Path) -> GameDraft {
    GameDraft {
        title: "Test Game".into(),
        root: None,
        entry: path.to_path_buf(),
        runner: RunnerKind::Native,
        explicit_runner: false,
        command: None,
        arguments: Vec::new(),
        cover: None,
        wine_prefix: None,
    }
}

fn executable(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn add_game(service: &Service, source: &Path) -> (u64, String) {
    let path = source.join("Game.sh");
    executable(&path);
    let Event::GameSaved { id } = service.dispatch(Message::AddGame(game(&path))).unwrap() else {
        panic!("save response expected");
    };
    let Event::Snapshot(snapshot) = service.dispatch(Message::Snapshot).unwrap() else {
        panic!("snapshot response expected");
    };
    let profile_id = snapshot
        .games
        .iter()
        .find(|game| game.id == id)
        .unwrap()
        .profile_id
        .clone();
    (id, profile_id)
}

fn profiles(service: &Service) -> Vec<ProfileSummary> {
    let Event::ProfilesListed(profiles) = service.dispatch(Message::ListProfiles).unwrap() else {
        panic!("profile list response expected");
    };
    profiles
}

fn find(profiles: &[ProfileSummary], game_id: u64) -> &ProfileSummary {
    profiles
        .iter()
        .find(|profile| profile.game_id == Some(game_id))
        .unwrap_or_else(|| panic!("profile for game {game_id} should be listed"))
}

fn orphan_id(seed: u128) -> String {
    Uuid::from_u128(seed).hyphenated().to_string()
}

#[test]
fn active_uncreated_and_unlinked_profiles_share_one_view_and_active_is_protected() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let (id, profile_id) = add_game(&service, temp.path());

    let listed = profiles(&service);
    assert_eq!(listed.len(), 1);
    let active = find(&listed, id);
    assert_eq!(active.game_title.as_deref(), Some("Test Game"));
    assert_eq!(active.profile_id, profile_id);
    assert!(!active.exists);
    assert_eq!(active.bytes, None);
    assert_eq!(
        active.directory,
        service.root().join("profiles").join(&profile_id)
    );

    let profile = service.root().join("profiles").join(&profile_id);
    fs::create_dir_all(profile.join("nested")).unwrap();
    fs::write(profile.join("top.txt"), "abc").unwrap();
    fs::write(profile.join("nested/data.bin"), "12345").unwrap();
    let unlinked_id = orphan_id(0xfeed);
    let unlinked = service.root().join("profiles").join(&unlinked_id);
    fs::create_dir_all(&unlinked).unwrap();
    fs::write(unlinked.join("save"), "1234567").unwrap();

    let listed = profiles(&service);
    assert_eq!(listed.len(), 2);
    let active = find(&listed, id);
    assert_eq!(active.game_title.as_deref(), Some("Test Game"));
    assert!(active.exists);
    assert_eq!(active.bytes, Some(8));
    let unlinked = listed
        .iter()
        .find(|profile| profile.profile_id == unlinked_id)
        .unwrap();
    assert_eq!(unlinked.game_title, None);
    assert!(unlinked.exists);
    assert_eq!(unlinked.bytes, Some(7));

    assert!(
        service
            .dispatch(Message::RemoveOrphanProfile {
                profile_id: profile_id.clone()
            })
            .is_err()
    );
    assert!(profile.join("top.txt").is_file());
    assert!(profile.join("nested/data.bin").is_file());
}

#[test]
fn size_tally_skips_nested_symlinks_and_noncanonical_aliases() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let root = service.root().join("profiles");
    let profile_id = orphan_id(5);
    let profile = root.join(&profile_id);
    fs::create_dir_all(profile.join("real")).unwrap();
    fs::write(profile.join("real/nested.bin"), "123456").unwrap();
    fs::write(profile.join("top.txt"), "abc").unwrap();

    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("big.bin"), "x".repeat(1024)).unwrap();
    fs::write(outside.join("single.bin"), "yy").unwrap();
    std::os::unix::fs::symlink(&outside, profile.join("nested-link")).unwrap();
    std::os::unix::fs::symlink(outside.join("single.bin"), profile.join("file-link")).unwrap();

    fs::create_dir_all(root.join("005")).unwrap();
    fs::write(root.join("005/alias.bin"), "ignored").unwrap();
    std::os::unix::fs::symlink(&outside, root.join(orphan_id(6))).unwrap();
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("notes/readme"), "ignored").unwrap();

    let listed = profiles(&service);
    assert_eq!(listed.len(), 1);
    let profile = listed
        .iter()
        .find(|profile| profile.profile_id == profile_id)
        .unwrap();
    assert_eq!(profile.game_title, None);
    assert!(profile.exists);
    assert_eq!(profile.bytes, Some(9));
    assert!(outside.join("big.bin").is_file());
    assert!(outside.join("single.bin").is_file());
}

#[test]
fn a_symlinked_profiles_root_is_not_opened_listed_or_deleted_through() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let (id, _) = add_game(&service, temp.path());

    let outside = temp.path().join("outside");
    fs::create_dir_all(outside.join("3")).unwrap();
    fs::write(outside.join("3/secret.txt"), "keep").unwrap();
    std::os::unix::fs::symlink(&outside, service.root().join("profiles")).unwrap();

    let listed = profiles(&service);
    assert_eq!(listed.len(), 1);
    let active = find(&listed, id);
    assert_eq!(active.game_title.as_deref(), Some("Test Game"));
    assert!(!active.exists);
    assert_eq!(active.bytes, None);

    assert!(
        service
            .dispatch(Message::RemoveOrphanProfile {
                profile_id: orphan_id(3)
            })
            .is_err()
    );
    assert!(outside.join("3/secret.txt").is_file());
    assert!(outside.join("3").is_dir());
    assert!(service.launch(id, None).is_err());
}

#[test]
fn an_unreadable_process_record_is_not_treated_as_safe_to_delete() {
    let temp = tempfile::tempdir().unwrap();
    let service = Service::new(temp.path().join("data"));
    let profile_id = orphan_id(1);
    let profile = service.root().join("profiles").join(&profile_id);
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join(".gamemanager-processes.toml"), "invalid = [").unwrap();
    fs::write(profile.join("save"), "keep").unwrap();
    let error = service
        .dispatch(Message::RemoveOrphanProfile {
            profile_id: profile_id.clone(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("could not verify profile use"));
    assert_eq!(fs::read_to_string(profile.join("save")).unwrap(), "keep");
}
