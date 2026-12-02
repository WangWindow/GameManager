//! Shared helpers for built-in runner plugins.
//!
//! Downloads, archive extraction, filesystem locking, staging and publication,
//! version markers, and component-requirement errors live here so that
//! component plugins can be composed without depending on the host crate.

#![forbid(unsafe_code)]

mod archive;
mod component;
mod download;

pub use archive::{exact_file, unpack};
pub use component::{
    InstallMode, backup_path, component_lock, ensure_directory, executable, make_executable,
    plain_directory, plain_file, read_version, recover, remove_path, replace_directory,
    require_installed, valid_version, write_version,
};
pub use download::{download_with_progress, fetch};

#[cfg(test)]
#[path = "../tests/unit/archive.rs"]
mod archive_tests;

#[cfg(test)]
#[path = "../tests/unit/component.rs"]
mod component_tests;

#[cfg(test)]
#[path = "../tests/unit/download.rs"]
mod download_tests;
