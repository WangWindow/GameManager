//! Private archive extraction safety checks.

use std::io;

use tar::{Builder, EntryType, Header};

use crate::archive::{EXPANDED_LIMIT, unpack};

#[test]
fn expanded_archive_budget_is_checked_before_copying_payloads() {
    let temp = tempfile::tempdir().unwrap();
    let mut header = Header::new_gnu();
    header.set_path("huge").unwrap();
    header.set_size(EXPANDED_LIMIT + 1);
    header.set_mode(0o600);
    header.set_cksum();
    let error = unpack(header.as_bytes().as_slice(), &temp.path().join("extract")).unwrap_err();
    assert!(error.to_string().contains("expanded size"), "{error}");
}

#[test]
fn symlink_chains_are_checked_against_the_completed_archive() {
    let temp = tempfile::tempdir().unwrap();
    let mut archive = Builder::new(Vec::new());
    for (name, target) in [("package/base", "../"), ("package/escape", "base/../..")] {
        let mut header = Header::new_gnu();
        header.set_entry_type(EntryType::Symlink);
        header.set_size(0);
        header.set_mode(0o777);
        header.set_link_name(target).unwrap();
        header.set_cksum();
        archive.append_data(&mut header, name, io::empty()).unwrap();
    }
    let bytes = archive.into_inner().unwrap();
    assert!(unpack(bytes.as_slice(), &temp.path().join("extract")).is_err());
}

#[test]
fn archive_symlinks_cannot_escape_or_redirect_later_writes() {
    let temp = tempfile::tempdir().unwrap();
    let mut archive = Builder::new(Vec::new());
    let mut header = Header::new_gnu();
    header.set_entry_type(EntryType::Symlink);
    header.set_size(0);
    header.set_mode(0o777);
    header.set_link_name("../../outside").unwrap();
    header.set_cksum();
    archive
        .append_data(&mut header, "package/link", io::empty())
        .unwrap();
    let bytes = archive.into_inner().unwrap();
    assert!(unpack(bytes.as_slice(), &temp.path().join("extract")).is_err());
    assert!(!temp.path().join("outside").exists());
}
