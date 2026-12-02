//! Private component publication rollback checks.

use std::fs;
use std::path::Path;

use crate::component::{backup_path, make_executable, replace_directory};

fn runtime(path: &Path, version: &str) {
    fs::create_dir_all(path).unwrap();
    fs::write(path.join("nw"), "binary").unwrap();
    make_executable(&path.join("nw")).unwrap();
    fs::write(path.join("icudtl.dat"), "data").unwrap();
    fs::write(path.join("version"), version).unwrap();
}

#[test]
fn replacement_rolls_back_failure_and_removes_old_on_success() {
    let temp = tempfile::tempdir().unwrap();
    let target = temp.path().join("nwjs");
    runtime(&target, "1.0.0");
    assert!(replace_directory(&temp.path().join("missing"), &target).is_err());
    assert_eq!(fs::read_to_string(target.join("version")).unwrap(), "1.0.0");
    let staged = temp.path().join("next");
    runtime(&staged, "2.0.0");
    replace_directory(&staged, &target).unwrap();
    assert_eq!(fs::read_to_string(target.join("version")).unwrap(), "2.0.0");
    assert!(!backup_path(&target).exists());
}
