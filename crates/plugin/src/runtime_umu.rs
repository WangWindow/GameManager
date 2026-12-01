//! UMU launcher installation and update.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use crate::archive::exact_file;
use crate::component::{InstallMode, ensure_directory, write_version};
use crate::download::download_with_progress;
use crate::runtime_python::ensure_python_with_progress;
use gamemanager_config::DEFINITIONS;
use gamemanager_core::{Component, OperationProgress};

pub fn install(
    root: &Path,
    parent: &Path,
    mode: InstallMode,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    ensure_python_with_progress(root, parent, progress)?;
    if matches!(mode, InstallMode::Reuse)
        && crate::component::installed(Component::Umu, root)?.is_some()
    {
        return Ok(());
    }
    let target = Component::Umu.directory(root);
    ensure_directory(&target)?;
    let staging = tempfile::tempdir_in(parent)?;
    let archive = staging.path().join("umu.tar");
    let url = DEFINITIONS
        .umu
        .archive
        .replace("{version}", &DEFINITIONS.umu.version);
    download_with_progress(&url, &archive, 16 * 1024 * 1024, "UMU", progress)?;
    progress(OperationProgress::Working {
        label: "Extracting UMU launcher",
    });
    let launcher = staging.path().join("umu-run");
    exact_file(
        File::open(archive)?,
        Path::new("umu/umu-run"),
        &launcher,
        8 * 1024 * 1024,
    )?;
    progress(OperationProgress::Working {
        label: "Publishing UMU launcher",
    });
    // Replacing only the zipapp preserves the shared Proton runtime.
    fs::rename(launcher, target.join("umu-run"))?;
    write_version(&target, &DEFINITIONS.umu.version)
}
