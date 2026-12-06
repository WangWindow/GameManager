//! Public named Wine prefix preparation, listing, readiness, and tool contract.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use gamemanager_plugin::{
    prefix_ready, prepare_wine_prefix, start_wine_tool, wine_list, wine_prefix_path,
};

fn executable(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn umu_fixture(root: &Path) {
    let umu = root.join("runtimes/umu");
    fs::create_dir_all(&umu).unwrap();
    fs::write(umu.join("umu-run"), "fixture").unwrap();
    fs::write(umu.join("version"), "1.4.4").unwrap();
    let python = gamemanager_config::python_path(root);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    executable(&python);
}

fn fake_umu_python(root: &Path) {
    let python = gamemanager_config::python_path(root);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    fs::write(
        &python,
        r#"#!/bin/sh
mkdir -p "$WINEPREFIX/drive_c"
: > "$WINEPREFIX/system.reg"
printf '%s\n' "$@" > "$WINEPREFIX/argv"
printf '%s\n' "$GAMEID" > "$WINEPREFIX/gameid"
printf '%s\n' "$UMU_FOLDERS_PATH" > "$WINEPREFIX/folders"
"#,
    )
    .unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();
}

fn failing_umu_python(root: &Path) {
    let python = gamemanager_config::python_path(root);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    fs::write(
        &python,
        r#"#!/bin/sh
mkdir -p "$WINEPREFIX/drive_c"
: > "$WINEPREFIX/system.reg"
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();
}

fn ready_prefix(path: &Path) {
    fs::create_dir_all(path.join("drive_c")).unwrap();
    fs::write(path.join("system.reg"), "prefix").unwrap();
}

fn pe_program(path: &Path) {
    let mut bytes = vec![0; 68];
    bytes[..2].copy_from_slice(b"MZ");
    bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
    bytes[64..].copy_from_slice(b"PE\0\0");
    fs::write(path, bytes).unwrap();
}

fn wait_for_text(path: &Path) -> String {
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
fn named_prefixes_are_distinct_from_default_and_listed_stably() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let default = wine_prefix_path(&root, None).unwrap();
    let named = wine_prefix_path(&root, Some("alpha")).unwrap();
    assert_eq!(default, root.join("runtimes/umu/wine"));
    assert_eq!(named, root.join("wine-prefixes/alpha"));
    assert_ne!(default, named);
    assert!(!named.starts_with(root.join("runtimes/umu")));

    ready_prefix(&root.join("wine-prefixes/alpha"));
    fs::create_dir_all(root.join("wine-prefixes/beta")).unwrap();
    for invalid in ["Default", "with_underscore", "a.b"] {
        fs::create_dir_all(root.join("wine-prefixes").join(invalid)).unwrap();
    }
    fs::write(root.join("wine-prefixes/not-a-directory"), "file").unwrap();

    let list = wine_list(&root).unwrap();
    assert_eq!(
        list,
        vec![
            ("alpha".to_owned(), root.join("wine-prefixes/alpha"), true),
            ("beta".to_owned(), root.join("wine-prefixes/beta"), false),
        ]
    );
}

#[test]
fn invalid_prefix_ids_and_traversal_are_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    for invalid in [
        "", "Default", "default", "-alpha", "alpha-", "al_pha", "a/b", "../alpha", "a.b",
    ] {
        assert!(
            wine_prefix_path(&root, Some(invalid)).is_err(),
            "{invalid:?}"
        );
    }
    let long = "x".repeat(49);
    assert!(wine_prefix_path(&root, Some(&long)).is_err());
    assert!(wine_prefix_path(&root, None).is_ok());
}

#[test]
fn managed_prefix_root_and_entries_reject_symlinks() {
    use std::os::unix::fs as unix_fs;

    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("outside");
    ready_prefix(&outside);

    let linked_root = temp.path().join("linked-root");
    fs::create_dir_all(&linked_root).unwrap();
    unix_fs::symlink(&outside, linked_root.join("wine-prefixes")).unwrap();
    assert!(wine_list(&linked_root).is_err());
    assert!(wine_prefix_path(&linked_root, Some("alpha")).is_err());

    let root = temp.path().join("data");
    fs::create_dir_all(root.join("wine-prefixes")).unwrap();
    unix_fs::symlink(&outside, root.join("wine-prefixes/linked")).unwrap();
    assert!(wine_list(&root).unwrap().is_empty());
    assert!(!prefix_ready(&root.join("wine-prefixes/linked")));
}

#[test]
fn prepare_named_and_default_prefixes_through_the_managed_umu_launcher() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    umu_fixture(&root);
    fake_umu_python(&root);

    prepare_wine_prefix(&root, Some("alpha")).unwrap();
    let named = root.join("wine-prefixes/alpha");
    assert!(prefix_ready(&named));
    let arguments = fs::read_to_string(named.join("argv")).unwrap();
    let arguments: Vec<_> = arguments.lines().collect();
    assert_eq!(&arguments[..2], ["-I", "-B"]);
    assert!(arguments[2].ends_with("runtimes/umu/umu-run"));
    assert_eq!(arguments[3], r"C:\windows\system32\wineboot.exe");
    assert_eq!(arguments[4], "-u");
    assert_eq!(
        fs::read_to_string(named.join("gameid")).unwrap().trim(),
        "gm-prefix-alpha"
    );
    assert_eq!(
        fs::read_to_string(named.join("folders")).unwrap().trim(),
        root.join("runtimes/umu/runtime").to_str().unwrap()
    );

    prepare_wine_prefix(&root, None).unwrap();
    let default = root.join("runtimes/umu/wine");
    assert!(prefix_ready(&default));
    assert_ne!(default, named);
    assert_eq!(
        fs::read_to_string(default.join("gameid")).unwrap().trim(),
        "umu-default"
    );
}

#[test]
fn prepare_rejects_a_failed_wineboot_even_when_a_ready_prefix_exists() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    umu_fixture(&root);
    failing_umu_python(&root);
    ready_prefix(&root.join("runtimes/umu/wine"));

    let error = prepare_wine_prefix(&root, None).unwrap_err();
    assert!(
        error.to_string().contains("Wine prefix preparation failed"),
        "{error}"
    );
}

#[test]
fn wine_tools_start_through_the_managed_launcher_and_validate_programs() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    umu_fixture(&root);
    fake_umu_python(&root);
    ready_prefix(&root.join("wine-prefixes/alpha"));
    ready_prefix(&root.join("wine-prefixes/beta"));

    let executable = temp.path().join("tool.exe");
    pe_program(&executable);
    start_wine_tool(&root, Some("alpha"), Some(&executable)).unwrap();
    let arguments = wait_for_text(&root.join("wine-prefixes/alpha/argv"));
    assert_eq!(arguments.lines().next_back(), executable.to_str());

    start_wine_tool(&root, Some("beta"), None).unwrap();
    let arguments = wait_for_text(&root.join("wine-prefixes/beta/argv"));
    let last = arguments.lines().next_back().unwrap();
    assert!(last.ends_with(r"windows\system32\winecfg.exe"), "{last}");

    assert!(start_wine_tool(&root, Some("alpha"), Some(Path::new("relative.exe"))).is_err());
    let not_exe = temp.path().join("tool.bin");
    fs::write(&not_exe, "not windows").unwrap();
    assert!(start_wine_tool(&root, Some("alpha"), Some(&not_exe)).is_err());
    let fake_exe = temp.path().join("fake-tool.exe");
    fs::write(&fake_exe, "not a PE despite the extension").unwrap();
    assert!(start_wine_tool(&root, Some("alpha"), Some(&fake_exe)).is_err());
}

#[test]
fn named_prefix_removal_rejects_default_links_and_active_use() {
    use gamemanager_plugin::remove_wine_prefix;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    let alpha = root.join("wine-prefixes/alpha");
    ready_prefix(&alpha);
    let outside = temp.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("wine-prefixes/beta")).unwrap();

    assert!(remove_wine_prefix(&root, "default").is_err());
    assert!(remove_wine_prefix(&root, "beta").is_err());
    assert!(outside.exists());

    let mut child = std::process::Command::new("/bin/sleep")
        .arg("2")
        .env("WINEPREFIX", &alpha)
        .spawn()
        .unwrap();
    let error = remove_wine_prefix(&root, "alpha").unwrap_err();
    assert!(error.to_string().contains("in use"), "{error}");
    child.kill().unwrap();
    child.wait().unwrap();

    remove_wine_prefix(&root, "alpha").unwrap();
    assert!(!alpha.exists());
}
