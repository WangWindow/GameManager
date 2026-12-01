//! Shared runtime identities and their managed install locations.

use std::path::{Path, PathBuf};

/// Supported user-visible components. Python is managed internally by UMU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    Nwjs,
    Umu,
}

impl Component {
    /// The complete fixed component list; Python is not an independent choice.
    pub const ALL: [Self; 2] = [Self::Nwjs, Self::Umu];

    /// Stable CLI name and installation-directory name.
    pub fn key(self) -> &'static str {
        match self {
            Self::Nwjs => "nwjs",
            Self::Umu => "umu",
        }
    }

    /// Human-readable name shown in component management.
    pub fn label(self) -> &'static str {
        match self {
            Self::Nwjs => "NW.js",
            Self::Umu => "UMU",
        }
    }

    /// One shared installation, never a per-game copy.
    pub fn directory(self, root: &Path) -> PathBuf {
        root.join("runtimes").join(self.key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_have_stable_keys_labels_and_shared_directories() {
        let root = Path::new("/data");
        assert_eq!(Component::ALL.len(), 2);
        assert_eq!(Component::Nwjs.key(), "nwjs");
        assert_eq!(Component::Umu.key(), "umu");
        assert_eq!(Component::Nwjs.label(), "NW.js");
        assert_eq!(Component::Umu.label(), "UMU");
        assert_eq!(Component::Nwjs.directory(root), root.join("runtimes/nwjs"));
        assert_eq!(Component::Umu.directory(root), root.join("runtimes/umu"));
    }
}
