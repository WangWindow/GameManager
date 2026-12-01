//! Automatic cover discovery rules loaded from `covers.toml`.
//!
//! Every candidate is an explicit path relative to a game root, so discovery
//! never walks the filesystem recursively. Resolved files must stay inside the
//! canonical game root and be regular files.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use serde::Deserialize;

/// Candidate directories, stems, and extensions used when a game has no
/// explicit cover and no NW.js package icon.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoverRules {
    /// Directories relative to the game root; an empty entry means the root.
    pub directories: Vec<String>,
    /// File stems tried inside every configured directory.
    pub stems: Vec<String>,
    /// Image extensions tried for every stem.
    pub extensions: Vec<String>,
}

static BUILTIN: OnceLock<CoverRules> = OnceLock::new();

fn builtin() -> &'static CoverRules {
    BUILTIN.get_or_init(|| {
        toml::from_str(include_str!("../covers.toml"))
            .expect("the shipped covers.toml must be valid")
    })
}

impl Default for CoverRules {
    fn default() -> Self {
        builtin().clone()
    }
}

impl CoverRules {
    /// Returns every candidate in deterministic priority order: directories
    /// first, then stems, then extensions.
    pub fn candidates(&self) -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        for directory in &self.directories {
            for stem in &self.stems {
                for extension in &self.extensions {
                    let name = format!("{stem}.{extension}");
                    candidates.push(if directory.is_empty() {
                        PathBuf::from(name)
                    } else {
                        Path::new(directory).join(name)
                    });
                }
            }
        }
        candidates
    }
}

/// The built-in discovery rules, compiled into the binary.
pub fn cover_rules() -> &'static CoverRules {
    builtin()
}

/// Checks whether an image extension is accepted by the built-in rules.
pub fn supported_cover(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            cover_rules()
                .extensions
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// Resolves one relative candidate inside a canonical game root.
///
/// Returns `None` for absolute paths, parent traversal, non-regular files, and
/// symbolic links that point outside the root.
pub fn resolve_cover(root: &Path, relative: &Path) -> Option<PathBuf> {
    if !is_relative_candidate(relative) {
        return None;
    }
    let root = fs::canonicalize(root).ok()?;
    resolve_beneath(&root, relative)
}

/// Searches the configured candidates in order and returns the first match.
pub fn discover_cover(root: &Path) -> Option<PathBuf> {
    let root = fs::canonicalize(root).ok()?;
    cover_rules()
        .candidates()
        .into_iter()
        .find_map(|relative| resolve_beneath(&root, &relative))
}

/// Reads the NW.js package icon from `package.json`, preferring the top-level
/// `icon` field over `window.icon`.
///
/// Malformed manifests, unsupported image extensions, and paths that resolve
/// outside the package root are ignored.
pub fn package_icon(root: &Path) -> Option<PathBuf> {
    let manifest = gamemanager_core::package_manifest(root).ok()?;
    let icon = manifest
        .get("icon")
        .and_then(|value| value.as_str())
        .or_else(|| manifest.get("window")?.get("icon")?.as_str())?;
    let icon = Path::new(icon);
    if supported_cover(icon) {
        resolve_cover(root, icon)
    } else {
        None
    }
}

fn resolve_beneath(root: &Path, relative: &Path) -> Option<PathBuf> {
    let candidate = fs::canonicalize(root.join(relative)).ok()?;
    (candidate.starts_with(root) && candidate.is_file()).then_some(candidate)
}

fn is_relative_candidate(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_) | Component::CurDir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_are_nonempty_and_deterministic() {
        let rules = cover_rules();
        assert!(!rules.directories.is_empty());
        assert!(!rules.stems.is_empty());
        assert!(!rules.extensions.is_empty());

        let candidates = rules.candidates();
        assert_eq!(candidates, cover_rules().candidates());
        assert_eq!(candidates.first(), Some(&PathBuf::from("cover.png")));
        assert!(candidates.contains(&PathBuf::from("icons/icon.png")));
        assert!(candidates.contains(&PathBuf::from("assets/cover.webp")));
        assert!(
            candidates
                .iter()
                .all(|candidate| is_relative_candidate(candidate))
        );
    }

    #[test]
    fn resolution_rejects_traversal_and_symbolic_link_escapes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir(&root).unwrap();
        let cover = root.join("cover.png");
        fs::write(&cover, "png").unwrap();

        assert_eq!(
            resolve_cover(&root, Path::new("cover.png")),
            Some(fs::canonicalize(&cover).unwrap())
        );
        assert!(resolve_cover(&root, Path::new("../cover.png")).is_none());
        assert!(resolve_cover(&root, Path::new("/etc/passwd")).is_none());
        assert!(resolve_cover(&root, Path::new("missing.png")).is_none());

        let outside = temp.path().join("outside.png");
        fs::write(&outside, "png").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("linked.png")).unwrap();
        assert!(resolve_cover(&root, Path::new("linked.png")).is_none());
    }

    #[test]
    fn package_icon_prefers_top_level_and_stays_inside_the_package() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("package");
        fs::create_dir_all(root.join("art")).unwrap();
        fs::write(root.join("index.html"), "<html>Game</html>").unwrap();
        let icon = root.join("art/icon.png");
        fs::write(&icon, "png").unwrap();
        fs::write(
            root.join("package.json"),
            r#"{"name":"game","main":"index.html","icon":"art/icon.png","window":{"icon":"art/window.png"}}"#,
        )
        .unwrap();
        assert_eq!(package_icon(&root), Some(fs::canonicalize(&icon).unwrap()));

        fs::write(
            root.join("package.json"),
            r#"{"name":"game","main":"index.html","window":{"icon":"art/icon.png"}}"#,
        )
        .unwrap();
        assert_eq!(package_icon(&root), Some(fs::canonicalize(&icon).unwrap()));

        let outside = temp.path().join("outside.png");
        fs::write(&outside, "png").unwrap();
        fs::write(
            root.join("package.json"),
            r#"{"name":"game","main":"index.html","icon":"../outside.png"}"#,
        )
        .unwrap();
        assert!(package_icon(&root).is_none());

        fs::write(
            root.join("package.json"),
            r#"{"name":"game","main":"index.html","icon":"art/icon.txt"}"#,
        )
        .unwrap();
        assert!(package_icon(&root).is_none());
    }
}
