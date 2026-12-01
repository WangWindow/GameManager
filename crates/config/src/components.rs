//! Pinned shared-component definitions from `components.toml`.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Definitions {
    pub umu: Umu,
    pub python: Python,
    pub nwjs: Nwjs,
}

#[derive(Deserialize)]
pub struct Umu {
    pub version: String,
    pub archive: String,
}

#[derive(Deserialize)]
pub struct Python {
    pub version: String,
    pub interpreter: String,
    pub uv_version: String,
}

#[derive(Deserialize)]
pub struct Nwjs {
    pub releases: String,
    pub archive: String,
}

pub static DEFINITIONS: LazyLock<Definitions> = LazyLock::new(|| {
    toml::from_str(include_str!("../components.toml"))
        .expect("shipped component definitions are valid")
});

/// Interpreter expected from the pinned managed CPython installation.
pub fn python_path(root: &Path) -> PathBuf {
    crate::Paths::new(root.to_path_buf())
        .python()
        .join("versions")
        .join(format!(
            "cpython-{}-linux-{}-gnu",
            DEFINITIONS.python.version,
            std::env::consts::ARCH
        ))
        .join("bin")
        .join(&DEFINITIONS.python.interpreter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_definitions_are_complete_and_have_archive_templates() {
        assert!(!DEFINITIONS.umu.version.is_empty());
        assert!(DEFINITIONS.umu.archive.contains("{version}"));
        assert!(!DEFINITIONS.python.interpreter.is_empty());
        assert!(python_path(Path::new("/data")).ends_with(format!(
            "runtimes/python/versions/cpython-{}-linux-{}-gnu/bin/{}",
            DEFINITIONS.python.version,
            std::env::consts::ARCH,
            DEFINITIONS.python.interpreter
        )));
    }
}
