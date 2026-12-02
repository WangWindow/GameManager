//! Internal managed Python installation used by UMU.
//!
//! The pinned interpreter is a private cache: no system Python is substituted.

#![forbid(unsafe_code)]

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::process::Command;

use flate2::read::GzDecoder;

use gamemanager_config::DEFINITIONS;
use gamemanager_config::Paths;
use gamemanager_core::{OperationProgress, invalid};
use gamemanager_plugin_utils::{
    component_lock, download_with_progress, ensure_directory, exact_file, executable,
    make_executable, recover, replace_directory,
};

/// Whether the pinned managed interpreter is already installed and executable.
pub fn ready(root: &Path) -> bool {
    executable(&gamemanager_config::python_path(root))
}

/// Installs the pinned managed Python used by UMU, reusing a complete install.
///
/// # Errors
///
/// Returns an error for unsupported platforms, download, extraction, or
/// filesystem failures. No system Python is substituted.
pub fn install(root: &Path) -> io::Result<()> {
    install_with_progress(root, &mut |_| {})
}

/// Installs managed Python while reporting download and preparation progress.
///
/// Acquires the shared component lock for the whole operation.
///
/// # Errors
///
/// Returns the same errors as [`install`].
pub fn install_with_progress(
    root: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    let parent = Paths::new(root.to_path_buf()).runtimes();
    let _lock = component_lock(&parent)?;
    ensure_python_with_progress(root, &parent, progress)
}

/// Ensures the managed interpreter exists, assuming the caller holds the
/// shared component lock.
///
/// The caller must already hold the shared component lock: this routine
/// neither acquires nor re-enters it, so UMU installation can ensure Python
/// under the lock the host component change already owns.
///
/// # Errors
///
/// Returns the same errors as [`install`].
pub fn ensure_python_with_progress(
    root: &Path,
    parent: &Path,
    progress: &mut dyn FnMut(OperationProgress),
) -> io::Result<()> {
    recover(&Paths::new(root.to_path_buf()).python())?;
    if executable(&gamemanager_config::python_path(root)) {
        return Ok(());
    }
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x86_64",
        "aarch64" => "aarch64",
        _ => {
            return Err(invalid("managed Python supports Linux x86_64 and aarch64"));
        }
    };
    if cfg!(target_env = "musl") {
        return Err(invalid("managed Python requires glibc"));
    }
    let stage = tempfile::tempdir_in(parent)?;
    let archive = stage.path().join("uv.tar.gz");
    let target = format!("uv-{arch}-unknown-linux-gnu");
    let url = format!(
        "https://github.com/astral-sh/uv/releases/download/{}/{target}.tar.gz",
        DEFINITIONS.python.uv_version
    );
    download_with_progress(&url, &archive, 128 * 1024 * 1024, "uv", progress)?;
    progress(OperationProgress::Working {
        label: "Extracting uv",
    });
    let uv = stage.path().join("uv");
    exact_file(
        GzDecoder::new(File::open(archive)?),
        &Path::new(&target).join("uv"),
        &uv,
        128 * 1024 * 1024,
    )?;
    make_executable(&uv)?;
    let runtime = stage.path().join("python");
    ensure_directory(&runtime)?;
    progress(OperationProgress::Working {
        label: "Installing managed Python",
    });
    let mut command = Command::new(uv);
    command.env_clear().args([
        "python",
        "install",
        &DEFINITIONS.python.version,
        "--no-config",
        "--no-bin",
    ]);
    for (name, suffix) in [
        ("HOME", "home"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_CONFIG_HOME", "config"),
        ("TMPDIR", "tmp"),
        ("UV_PYTHON_INSTALL_DIR", "versions"),
        ("UV_PYTHON_BIN_DIR", "bin"),
        ("UV_CACHE_DIR", "cache"),
    ] {
        let path = runtime.join(suffix);
        fs::create_dir_all(&path)?;
        command.env(name, path);
    }
    command.env("UV_NO_CONFIG", "1").current_dir(&runtime);
    let output = command.output()?;
    if !output.status.success() {
        return Err(io::Error::other(format!(
            "Python installation failed: {}",
            String::from_utf8_lossy(&output.stderr)
                .chars()
                .take(2000)
                .collect::<String>(),
        )));
    }
    let interpreter = runtime
        .join("versions")
        .join(format!(
            "cpython-{}-linux-{arch}-gnu",
            DEFINITIONS.python.version
        ))
        .join("bin")
        .join(&DEFINITIONS.python.interpreter);
    if !executable(&interpreter) {
        return Err(invalid(
            "Python installer did not produce the managed interpreter",
        ));
    }
    progress(OperationProgress::Working {
        label: "Publishing managed Python",
    });
    replace_directory(&runtime, &Paths::new(root.to_path_buf()).python())
}
