//! Application data paths shared by configuration, services, and launch.

use std::path::{Path, PathBuf};

pub const LIBRARY_FILE: &str = "library.toml";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn library(&self) -> PathBuf {
        self.root.join(LIBRARY_FILE)
    }

    pub fn profiles(&self) -> PathBuf {
        self.root.join("profiles")
    }

    pub fn profile(&self, id: u64) -> PathBuf {
        self.profiles().join(id.to_string())
    }

    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtimes")
    }

    pub fn component(&self, key: &str) -> PathBuf {
        self.runtimes().join(key)
    }

    pub fn python(&self) -> PathBuf {
        self.component("python")
    }

    /// The original default Wine prefix for UMU games.
    pub fn wine(&self) -> PathBuf {
        self.component("umu").join("wine")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_paths_are_rooted_and_component_directories_are_stable() {
        let paths = Paths::new(PathBuf::from("/data"));
        assert_eq!(paths.root(), Path::new("/data"));
        assert_eq!(paths.library(), Path::new("/data/library.toml"));
        assert_eq!(paths.profile(7), Path::new("/data/profiles/7"));
        assert_eq!(paths.runtimes(), Path::new("/data/runtimes"));
        assert_eq!(paths.component("nwjs"), Path::new("/data/runtimes/nwjs"));
        assert_eq!(paths.python(), Path::new("/data/runtimes/python"));
        assert_eq!(paths.wine(), Path::new("/data/runtimes/umu/wine"));
    }
}
