//! Typed launch targets and runner-specific input validation.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The supported launch methods. External is chosen manually.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunnerKind {
    Native,
    Nwjs,
    Umu,
    External,
}

impl RunnerKind {
    /// Display order; only the first three kinds can be detected by scanning.
    pub const ALL: [Self; 4] = [Self::Native, Self::Nwjs, Self::Umu, Self::External];

    /// User-facing name, independent of the serialized target representation.
    pub fn label(self) -> &'static str {
        match self {
            Self::Native => "Native",
            Self::Nwjs => "NW.js",
            Self::Umu => "UMU",
            Self::External => "External",
        }
    }
}

/// A runner and the input it consumes, stored together to avoid mismatched fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LaunchTarget {
    Native { program: PathBuf },
    Nwjs { entry: NwjsEntry },
    Umu { program: PathBuf },
    External { program: PathBuf, input: PathBuf },
}

/// NW.js consumes a package directory or an HTML document, not an executable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NwjsEntry {
    Package { root: PathBuf },
    Html { document: PathBuf },
}

impl LaunchTarget {
    /// Derives the runner from the target rather than storing a second choice.
    pub fn kind(&self) -> RunnerKind {
        match self {
            Self::Native { .. } => RunnerKind::Native,
            Self::Nwjs { .. } => RunnerKind::Nwjs,
            Self::Umu { .. } => RunnerKind::Umu,
            Self::External { .. } => RunnerKind::External,
        }
    }

    /// The selected input; package targets identify their directory.
    pub fn path(&self) -> &Path {
        match self {
            Self::Native { program } | Self::Umu { program } => program,
            Self::Nwjs {
                entry: NwjsEntry::Package { root },
            } => root,
            Self::Nwjs {
                entry: NwjsEntry::Html { document },
            } => document,
            Self::External { input, .. } => input,
        }
    }

    /// Default working directory when an import has no explicit game root.
    pub fn directory(&self) -> &Path {
        match self {
            Self::Nwjs {
                entry: NwjsEntry::Package { root },
            } => root,
            _ => self.path().parent().unwrap_or(Path::new("/")),
        }
    }

    /// Detects an explicitly chosen entry. Unknown files remain unclassified.
    ///
    /// # Errors
    ///
    /// Returns an error if the input cannot be resolved or read. HTML is accepted
    /// here even without game markers; folder scanning uses a narrower policy.
    pub fn detect(path: &Path) -> io::Result<Option<Self>> {
        let path = fs::canonicalize(path)?;
        if path.is_dir() {
            return Ok(package_manifest(&path).is_ok().then_some(Self::Nwjs {
                entry: NwjsEntry::Package { root: path },
            }));
        }
        if !path.is_file() {
            return Ok(None);
        }
        if path.file_name().is_some_and(|name| name == "package.json") {
            let root = path
                .parent()
                .expect("a canonical manifest file has a parent")
                .to_path_buf();
            package_manifest(&root)?;
            return Ok(Some(Self::Nwjs {
                entry: NwjsEntry::Package { root },
            }));
        }
        if is_html(&path) {
            return Ok(Some(Self::Nwjs {
                entry: NwjsEntry::Html { document: path },
            }));
        }
        if is_windows(&path)? {
            return Ok(Some(Self::Umu { program: path }));
        }
        if is_native(&path)? {
            return Ok(Some(Self::Native { program: path }));
        }
        Ok(None)
    }

    /// Canonicalizes input paths without resolving a bare external command.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing or incompatible input or an invalid command.
    pub fn into_normalized(self) -> io::Result<Self> {
        let path = fs::canonicalize(self.path())?;
        let target = match self {
            Self::Native { .. } => Self::Native { program: path },
            Self::Umu { .. } => Self::Umu { program: path },
            Self::Nwjs {
                entry: NwjsEntry::Package { .. },
            } => Self::Nwjs {
                entry: NwjsEntry::Package { root: path },
            },
            Self::Nwjs {
                entry: NwjsEntry::Html { .. },
            } => Self::Nwjs {
                entry: NwjsEntry::Html { document: path },
            },
            Self::External { program, .. } => Self::External {
                program,
                input: path,
            },
        };
        target.validate()?;
        Ok(target)
    }

    /// Validates the filesystem contract immediately before import or launch.
    ///
    /// # Errors
    ///
    /// Returns an error for a missing input, wrong input type, invalid package,
    /// non-executable native program, or invalid external command. External input
    /// needs no executable permission or recognized format.
    pub fn validate(&self) -> io::Result<()> {
        self.validate_shape()?;
        match self {
            Self::Native { program } if is_native(program)? => Ok(()),
            Self::Umu { program } if is_windows(program)? => Ok(()),
            Self::Nwjs {
                entry: NwjsEntry::Package { root },
            } => package_manifest(root).map(|_| ()),
            Self::Nwjs {
                entry: NwjsEntry::Html { document },
            } if document.is_file() => Ok(()),
            Self::External { input, .. } if input.is_file() => Ok(()),
            _ => Err(invalid(&format!(
                "{} cannot use the selected entry: {}",
                self.kind().label(),
                self.path().display(),
            ))),
        }
    }

    /// Checks serialized structure without requiring an attached game drive.
    ///
    /// # Errors
    ///
    /// Returns an error for relative inputs, non-HTML document paths, or a custom
    /// command that is neither an absolute path nor a bare executable name.
    pub fn validate_shape(&self) -> io::Result<()> {
        if !self.path().is_absolute() {
            return Err(invalid("game entry must be an absolute path"));
        }
        if let Self::Nwjs {
            entry: NwjsEntry::Html { document },
        } = self
            && !is_html(document)
        {
            return Err(invalid("NW.js HTML entries must end in .html or .htm"));
        }
        if let Self::External { program, .. } = self {
            let bare = program.components().count() == 1
                && matches!(program.components().next(), Some(Component::Normal(_)));
            if (!program.is_absolute() && !bare) || program.file_name().is_none() {
                return Err(invalid(
                    "external command must be an absolute path or executable name",
                ));
            }
        }
        Ok(())
    }
}

/// Identifies explicit HTML inputs; it does not infer whether a page is a game.
pub fn is_html(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Reads a bounded manifest without requiring platform-specific optional keys.
///
/// # Errors
///
/// Returns an error if the package is missing, too large, invalid JSON, or lacks
/// its name/main strings. NW.js resolves the main URL or file itself.
pub fn package_manifest(root: &Path) -> io::Result<serde_json::Value> {
    let path = root.join("package.json");
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err(invalid("package.json must be a regular, non-symlink file"));
    }
    let mut data = Vec::new();
    File::open(&path)?
        .take(512 * 1024 + 1)
        .read_to_end(&mut data)?;
    if data.len() > 512 * 1024 {
        return Err(invalid("package.json exceeds 512 KiB"));
    }
    let value: serde_json::Value = serde_json::from_slice(&data).map_err(io::Error::other)?;
    for key in ["name", "main"] {
        if !value
            .get(key)
            .and_then(|v| v.as_str())
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Err(invalid(&format!(
                "package.json needs a non-empty {key} string"
            )));
        }
    }
    Ok(value)
}

/// Checks a DOS header and its referenced PE signature, without executing it.
///
/// # Errors
///
/// Returns an error when the file cannot be opened, read, or sought.
pub fn is_windows(path: &Path) -> io::Result<bool> {
    if !fs::metadata(path)?.is_file() {
        return Ok(false);
    }
    let mut file = File::open(path)?;
    let mut header = [0; 64];
    match file.read_exact(&mut header) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(false),
        Err(error) => return Err(error),
    }
    if &header[..2] != b"MZ" {
        return Ok(false);
    }
    let offset = u32::from_le_bytes([header[60], header[61], header[62], header[63]]) as u64;
    if offset < 64 || offset + 4 > file.metadata()?.len() {
        return Ok(false);
    }
    file.seek(SeekFrom::Start(offset))?;
    let mut signature = [0; 4];
    file.read_exact(&mut signature)?;
    Ok(signature == *b"PE\0\0")
}

/// Native files require execute permission and a host ELF or absolute shebang.
///
/// # Errors
///
/// Returns an error if file metadata or the bounded header cannot be read.
pub fn is_native(path: &Path) -> io::Result<bool> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
        return Ok(false);
    }
    let mut header = Vec::with_capacity(256);
    File::open(path)?.take(256).read_to_end(&mut header)?;
    let length = header.len();
    let bytes = header.as_slice();
    if bytes.starts_with(b"#!") {
        let line_end = bytes
            .iter()
            .position(|byte| *byte == b'\n')
            .unwrap_or(length);
        if line_end == 256 {
            return Ok(false);
        }
        return Ok(std::str::from_utf8(&bytes[..line_end])
            .ok()
            .is_some_and(|line| !line.contains('\0') && line[2..].trim_start().starts_with('/')));
    }
    if length < 20 || !bytes.starts_with(b"\x7fELF") {
        return Ok(false);
    }
    let machine = match bytes[5] {
        1 => u16::from_le_bytes([bytes[18], bytes[19]]),
        2 => u16::from_be_bytes([bytes[18], bytes[19]]),
        _ => return Ok(false),
    };
    let expected = match std::env::consts::ARCH {
        "x86_64" => 62,
        "aarch64" => 183,
        "x86" => 3,
        "arm" => 40,
        "riscv64" => 243,
        _ => return Ok(false),
    };
    Ok(machine == expected)
}

/// Creates a validation error, distinct from filesystem and process failures.
pub fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_executable_manifest_and_html_are_valid_nwjs_entries() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(
            temp.path().join("package.json"),
            r#"{"name":"game","main":"index.html"}"#,
        )
        .unwrap();
        fs::write(temp.path().join("index.html"), "<html>Game</html>").unwrap();
        let target = LaunchTarget::detect(&temp.path().join("package.json"))
            .unwrap()
            .unwrap();
        assert!(matches!(
            target,
            LaunchTarget::Nwjs {
                entry: NwjsEntry::Package { .. }
            }
        ));
        target.validate().unwrap();
        LaunchTarget::detect(&temp.path().join("index.html"))
            .unwrap()
            .unwrap()
            .validate()
            .unwrap();
    }

    #[test]
    fn unknown_input_is_only_accepted_by_explicit_external_target() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("custom.data");
        fs::write(&input, "anything").unwrap();
        assert!(LaunchTarget::detect(&input).unwrap().is_none());
        LaunchTarget::External {
            program: "custom-tool".into(),
            input,
        }
        .validate()
        .unwrap();
    }

    #[test]
    fn script_validation_reads_the_interpreter_not_the_body_encoding() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("game.sh");
        fs::write(&path, b"#!/bin/sh\n# binary asset marker: \xff\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            is_native(&path).unwrap(),
            "the script body does not define its interpreter"
        );
    }

    #[test]
    fn target_shape_rejects_impossible_html_and_empty_external_command() {
        let target = LaunchTarget::Nwjs {
            entry: NwjsEntry::Html {
                document: "/game/program.exe".into(),
            },
        };
        assert!(target.validate_shape().is_err());
        assert!(
            LaunchTarget::External {
                program: "".into(),
                input: "/game/input".into()
            }
            .validate_shape()
            .is_err()
        );
    }
    #[test]
    fn html_detection_is_case_insensitive_and_ignores_other_extensions() {
        assert!(is_html(Path::new("game.HTML")));
        assert!(is_html(Path::new("game.htm")));
        assert!(!is_html(Path::new("game.html.txt")));
        assert!(!is_html(Path::new("game")));
    }

    #[test]
    fn manifest_requires_a_regular_file_with_name_and_main() {
        let temp = tempfile::tempdir().unwrap();
        assert!(package_manifest(temp.path()).is_err());
        fs::write(temp.path().join("package.json"), "{").unwrap();
        assert!(package_manifest(temp.path()).is_err());
        fs::write(temp.path().join("package.json"), "{}").unwrap();
        assert!(package_manifest(temp.path()).is_err());
        fs::write(
            temp.path().join("package.json"),
            r#"{"name":"game","main":"index.html"}"#,
        )
        .unwrap();
        assert!(package_manifest(temp.path()).is_ok());

        let target = temp.path().join("real.json");
        fs::write(&target, r#"{"name":"game","main":"index.html"}"#).unwrap();
        let link = temp.path().join("link.json");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        fs::remove_file(temp.path().join("package.json")).unwrap();
        fs::rename(&link, temp.path().join("package.json")).unwrap();
        assert!(package_manifest(temp.path()).is_err());
    }

    #[test]
    fn windows_and_native_detection_reject_partial_or_non_executable_files() {
        let temp = tempfile::tempdir().unwrap();
        let pe = temp.path().join("Game.exe");
        let mut bytes = vec![0; 68];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&64_u32.to_le_bytes());
        bytes[64..].copy_from_slice(b"PE\0\0");
        fs::write(&pe, &bytes).unwrap();
        assert!(is_windows(&pe).unwrap());

        let mz_only = temp.path().join("partial.exe");
        fs::write(&mz_only, b"MZ").unwrap();
        assert!(!is_windows(&mz_only).unwrap());

        let plain = temp.path().join("plain.sh");
        fs::write(&plain, "#!/bin/sh\nexit 0\n").unwrap();
        assert!(!is_native(&plain).unwrap());
        fs::set_permissions(&plain, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(is_native(&plain).unwrap());

        let relative = temp.path().join("relative.sh");
        fs::write(&relative, "#!bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&relative, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(!is_native(&relative).unwrap());
    }
}
