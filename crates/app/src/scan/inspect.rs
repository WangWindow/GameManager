//! Package and RPG Maker marker inspection.

use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn rpg_entry(dir: &Path) -> Option<PathBuf> {
    for root in [dir.to_path_buf(), dir.join("www")] {
        if !fs::symlink_metadata(&root).is_ok_and(|meta| meta.is_dir()) {
            continue;
        }
        let html = root.join("index.html");
        let marker = fs::symlink_metadata(root.join("js")).is_ok_and(|meta| meta.is_dir())
            && ["rpg_core.js", "rmmz_core.js"].iter().any(|name| {
                fs::symlink_metadata(root.join("js").join(name)).is_ok_and(|meta| meta.is_file())
            });
        if marker && fs::symlink_metadata(&html).is_ok_and(|meta| meta.is_file()) {
            return Some(html);
        }
    }
    None
}
