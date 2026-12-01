//! Public component installation, recovery, removal, and Python status contract.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use gamemanager_core::Component;
use gamemanager_plugin::{
    install, install_managed_python, installed, managed_python_ready, prefix_ready, remove,
};

fn executable(path: &Path) {
    fs::write(path, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn runtime(path: &Path, version: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("nw"), "binary").unwrap();
    fs::set_permissions(path.join("nw"), fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(path.join("icudtl.dat"), "data").unwrap();
    fs::write(path.join("version"), version).unwrap();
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

fn ready_prefix(path: &Path) {
    fs::create_dir_all(path.join("drive_c")).unwrap();
    fs::write(path.join("system.reg"), "prefix").unwrap();
}

#[test]
fn removing_an_absent_component_does_not_initialize_storage() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("new-data");
    for component in Component::ALL {
        remove(component, &root).unwrap();
    }
    assert!(!root.exists());
}

#[test]
fn install_reuses_complete_runtime_offline_and_remove_preserves_profiles() {
    let temp = tempfile::tempdir().unwrap();
    let component = Component::Nwjs;
    runtime(&component.directory(temp.path()), "1.2.3");
    install(component, temp.path()).unwrap();
    let save = temp.path().join("profiles/1/save");
    fs::create_dir_all(save.parent().unwrap()).unwrap();
    fs::write(&save, "progress").unwrap();
    remove(component, temp.path()).unwrap();
    assert_eq!(fs::read_to_string(save).unwrap(), "progress");
}

#[test]
fn recovery_restores_a_complete_backup_before_offline_install() {
    let temp = tempfile::tempdir().unwrap();
    let target = Component::Nwjs.directory(temp.path());
    let backup = target.with_extension("previous");
    runtime(&backup, "1.2.3");
    install(Component::Nwjs, temp.path()).unwrap();
    assert_eq!(
        installed(Component::Nwjs, temp.path()).unwrap().as_deref(),
        Some("1.2.3")
    );
    assert!(!backup.exists());
}

#[test]
fn umu_reinstall_reuses_launcher_without_touching_a_preserved_prefix_backup() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    umu_fixture(&root);
    let backup = root.join("runtimes/umu.previous/wine");
    ready_prefix(&backup);

    install(Component::Umu, &root).unwrap();

    assert_eq!(
        installed(Component::Umu, &root).unwrap().as_deref(),
        Some("1.4.4")
    );
    assert!(prefix_ready(&backup));
}

#[test]
fn removing_a_runtime_symlink_never_removes_its_target() {
    use std::os::unix::fs as unix_fs;

    let temp = tempfile::tempdir().unwrap();
    let outside = temp.path().join("outside");
    runtime(&outside, "1.2.3");
    let target = Component::Nwjs.directory(temp.path());
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    unix_fs::symlink(&outside, &target).unwrap();
    remove(Component::Nwjs, temp.path()).unwrap();
    assert_eq!(
        fs::read_to_string(outside.join("version")).unwrap(),
        "1.2.3"
    );
}

#[test]
fn umu_removal_keeps_default_prefix_and_backups_but_removes_launcher_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    umu_fixture(&root);
    let umu = root.join("runtimes/umu");
    fs::create_dir_all(umu.join("runtime")).unwrap();
    ready_prefix(&umu.join("wine"));
    ready_prefix(&root.join("runtimes/umu.previous/wine"));

    remove(Component::Umu, &root).unwrap();

    assert!(!umu.join("umu-run").exists());
    assert!(!umu.join("version").exists());
    assert!(!umu.join("runtime").exists());
    assert!(prefix_ready(&umu.join("wine")));
    assert!(prefix_ready(&root.join("runtimes/umu.previous/wine")));
    assert_eq!(installed(Component::Umu, &root).unwrap(), None);
}

#[test]
fn managed_python_install_reuses_an_existing_interpreter() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("data");
    assert!(!managed_python_ready(&root));
    let python = gamemanager_config::python_path(&root);
    fs::create_dir_all(python.parent().unwrap()).unwrap();
    let script = "#!/bin/sh\nexit 0\n";
    fs::write(&python, script).unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(managed_python_ready(&root));
    install_managed_python(&root).unwrap();
    assert_eq!(fs::read_to_string(&python).unwrap(), script);
    assert!(managed_python_ready(&root));
}
