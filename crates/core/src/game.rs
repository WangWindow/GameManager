//! Stored games and the user-selected fields used to import or edit them.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::runner::{LaunchTarget, RunnerKind, invalid};

/// A stored game with a runner-specific target and its own stable profile ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    /// Positive, monotonic identifier used by the application API.
    pub id: u64,
    /// Stable UUID directory name for this game's writable profile.
    #[serde(default)]
    pub profile_id: String,
    /// Non-blank display name.
    pub title: String,
    /// Working directory containing the selected input.
    pub root: PathBuf,
    /// Canonical input coupled to the runner that consumes it.
    pub target: LaunchTarget,
    /// Literal arguments; supported placeholders are expanded without a shell.
    pub arguments: Vec<String>,
    /// Optional user-selected cover. Missing automatic covers are harmless.
    pub cover: Option<PathBuf>,
    /// Named Wine prefix; omission keeps existing games on the default prefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wine_prefix: Option<String>,
}

/// Complete user-selected fields for an import or edit.
#[derive(Clone, Debug)]
pub struct NewGame {
    pub title: String,
    /// `None` infers the working directory from the selected target.
    pub root: Option<PathBuf>,
    pub target: LaunchTarget,
    pub arguments: Vec<String>,
    pub cover: Option<PathBuf>,
    pub wine_prefix: Option<String>,
}

impl NewGame {
    /// Creates an import with inferred root, automatic cover, and no arguments.
    pub fn from_target(title: String, target: LaunchTarget) -> Self {
        Self {
            title,
            root: None,
            target,
            arguments: Vec::new(),
            cover: None,
            wine_prefix: None,
        }
    }

    pub fn prepare(self) -> io::Result<Self> {
        validate_text(&self.title, &self.arguments)?;
        let target = self.target.into_normalized()?;
        validate_game_prefix(target.kind(), self.wine_prefix.as_deref())?;
        let root = fs::canonicalize(self.root.as_deref().unwrap_or(target.directory()))?;
        if !root.is_dir() || !target.path().starts_with(&root) {
            return Err(invalid("game directory must contain the selected entry"));
        }
        let cover = self.cover.map(fs::canonicalize).transpose()?;
        if cover.as_ref().is_some_and(|path| !path.is_file()) {
            return Err(invalid("cover must be a regular file"));
        }
        Ok(Self {
            title: self.title,
            target,
            root: Some(root),
            arguments: self.arguments,
            cover,
            wine_prefix: self.wine_prefix,
        })
    }
}

/// Validates a Wine prefix identifier before it can be used as a path component.
/// The default prefix is represented by `None`, not an identifier.
pub fn validate_wine_prefix_id(id: &str) -> io::Result<()> {
    let alphanumeric = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit();
    if id.len() > 48
        || id == "default"
        || !id.bytes().next().is_some_and(alphanumeric)
        || !id.bytes().last().is_some_and(alphanumeric)
        || !id.bytes().all(|byte| alphanumeric(byte) || byte == b'-')
    {
        return Err(invalid(
            "use 1–48 lowercase letters, digits, or hyphens, starting and ending with a letter or digit; 'default' is reserved",
        ));
    }
    Ok(())
}

/// Rejects Wine prefix selections for runners that cannot use them.
pub fn validate_game_prefix(runner: RunnerKind, prefix: Option<&str>) -> io::Result<()> {
    if let Some(id) = prefix {
        if runner != RunnerKind::Umu {
            return Err(invalid("only UMU games can select a Wine prefix"));
        }
        validate_wine_prefix_id(id)?;
    }
    Ok(())
}

pub fn validate_text(title: &str, arguments: &[String]) -> io::Result<()> {
    if title.trim().is_empty() {
        return Err(invalid("title cannot be empty"));
    }
    if arguments.iter().any(|arg| arg.contains('\0')) {
        return Err(invalid("arguments cannot contain NUL"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    fn script(directory: &Path, name: &str) -> PathBuf {
        let path = directory.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        path
    }

    #[test]
    fn prepare_infers_root_canonicalizes_paths_and_keeps_arguments() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir(&root).unwrap();
        let program = script(&root, "run.sh");
        let cover = root.join("cover.png");
        fs::write(&cover, "png").unwrap();
        let prepared = NewGame {
            title: "Example".into(),
            root: None,
            target: LaunchTarget::Native {
                program: program.clone(),
            },
            arguments: vec!["--file=${game_path}".into()],
            cover: Some(cover.clone()),
            wine_prefix: None,
        }
        .prepare()
        .unwrap();
        assert_eq!(prepared.root, Some(fs::canonicalize(&root).unwrap()));
        assert_eq!(prepared.target.path(), fs::canonicalize(&program).unwrap());
        assert_eq!(prepared.cover, Some(fs::canonicalize(&cover).unwrap()));
        assert_eq!(prepared.arguments, ["--file=${game_path}"]);
    }

    #[test]
    fn prepare_rejects_blank_text_nul_arguments_and_an_outside_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir(&root).unwrap();
        let program = script(&root, "run.sh");
        let base = NewGame {
            title: "Example".into(),
            root: None,
            target: LaunchTarget::Native {
                program: program.clone(),
            },
            arguments: Vec::new(),
            cover: None,
            wine_prefix: None,
        };

        let mut blank = base.clone();
        blank.title = "   ".into();
        assert!(blank.prepare().unwrap_err().to_string().contains("title"));

        let mut nul = base.clone();
        nul.arguments.push("bad\0argument".into());
        assert!(
            nul.prepare()
                .unwrap_err()
                .to_string()
                .contains("cannot contain NUL")
        );

        let mut outside = base;
        outside.root = Some(temp.path().join("other"));
        fs::create_dir(temp.path().join("other")).unwrap();
        assert!(
            outside
                .prepare()
                .unwrap_err()
                .to_string()
                .contains("must contain")
        );
    }

    #[test]
    fn prepare_rejects_a_missing_cover() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir(&root).unwrap();
        let program = script(&root, "run.sh");
        let error = NewGame {
            title: "Example".into(),
            root: None,
            target: LaunchTarget::Native { program },
            arguments: Vec::new(),
            cover: Some(temp.path().join("missing.png")),
            wine_prefix: None,
        }
        .prepare()
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
