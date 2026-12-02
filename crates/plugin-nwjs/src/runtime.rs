//! NW.js installation and update.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use flate2::read::GzDecoder;

use gamemanager_config::DEFINITIONS;
use gamemanager_core::{Component, OperationProgress};
use gamemanager_plugin_utils::{
    download_with_progress, fetch, make_executable, plain_file, replace_directory, unpack,
    valid_version, write_version,
};

use crate::component::installed;

const DOWNLOAD_LIMIT: u64 = 512 * 1024 * 1024;

pub fn install(
    root: &Path,
    parent: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    // The caller (the component change lifecycle) holds the shared component
    // lock; staging is created beneath the same runtimes directory.
    progress(OperationProgress::Working {
        label: "Checking NW.js release",
    });
    let value: serde_json::Value =
        serde_json::from_slice(&fetch(&DEFINITIONS.nwjs.releases, 4 * 1024 * 1024)?)
            .map_err(io::Error::other)?;
    let version = value
        .get("stable")
        .and_then(|v| v.as_str())
        .ok_or_else(|| gamemanager_core::invalid("NW.js stable version is missing"))?
        .trim_start_matches('v');
    if !valid_version(version) {
        return Err(gamemanager_core::invalid("invalid NW.js stable version"));
    }
    if installed(root)?.as_deref() == Some(version) {
        return Ok(());
    }
    let platform = platform()?;
    let url = DEFINITIONS
        .nwjs
        .archive
        .replace("{version}", version)
        .replace("{platform}", platform);
    let staging = tempfile::tempdir_in(parent)?;
    let archive = staging.path().join("archive.tar.gz");
    download_with_progress(&url, &archive, DOWNLOAD_LIMIT, "NW.js", progress)?;
    progress(OperationProgress::Working {
        label: "Extracting NW.js",
    });
    let extracted = staging.path().join("files");
    unpack(GzDecoder::new(File::open(archive)?), &extracted)?;
    let runtime = extracted.join(format!("nwjs-v{version}-{platform}"));
    if !plain_file(&runtime.join("nw"))
        || !plain_file(&runtime.join("icudtl.dat"))
        || fs::read_dir(&extracted)?.count() != 1
    {
        return Err(gamemanager_core::invalid(
            "incomplete or unexpected NW.js archive",
        ));
    }
    make_executable(&runtime.join("nw"))?;
    write_version(&runtime, version)?;
    progress(OperationProgress::Working {
        label: "Publishing NW.js",
    });
    replace_directory(&runtime, &Component::Nwjs.directory(root))
}

fn platform() -> io::Result<&'static str> {
    match std::env::consts::ARCH {
        "x86_64" => Ok("linux-x64"),
        "aarch64" => Ok("linux-arm64"),
        _ => Err(gamemanager_core::invalid(
            "NW.js supports Linux x86_64 and aarch64",
        )),
    }
}
