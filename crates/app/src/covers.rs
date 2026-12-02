//! Resolves game covers and caches embedded Windows icons outside the game tree.

use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use gamemanager_core::{Game, LaunchTarget, NwjsEntry};
use icoextract_rs::{ExtractedIcon, IconExtractor};
use tempfile::NamedTempFile;

const EXE_LIMIT: u64 = 64 * 1024 * 1024;
const ICON_DATA_LIMIT: u64 = 8 * 1024 * 1024;

pub(super) fn discover(game: &Game, data_root: &Path) -> Option<PathBuf> {
    game.cover
        .as_ref()
        .filter(|path| path.is_file())
        .cloned()
        .or_else(|| match &game.target {
            LaunchTarget::Nwjs {
                entry: NwjsEntry::Package { root },
            } => gamemanager_config::package_icon(root),
            _ => None,
        })
        .or_else(|| gamemanager_config::discover_cover(&game.root))
        .or_else(|| match &game.target {
            LaunchTarget::Umu { program } => cached_icon(data_root, game.id, program),
            _ => None,
        })
}

fn cached_icon(data_root: &Path, game_id: u64, program: &Path) -> Option<PathBuf> {
    let metadata = fs::metadata(program).ok()?;
    if !metadata.is_file() || metadata.len() > EXE_LIMIT {
        return None;
    }

    // The UI caches images by path; a replacement EXE needs a new cache name.
    let mut key = DefaultHasher::new();
    (
        program,
        metadata.dev(),
        metadata.ino(),
        metadata.len(),
        metadata.modified().ok(),
        metadata.ctime(),
        metadata.ctime_nsec(),
    )
        .hash(&mut key);
    let directory = data_root.join("cache/exe-icons");
    let path = directory.join(format!("{game_id}-{:016x}.ico", key.finish()));
    if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
        return Some(path);
    }

    let icon = read_icon(program)?;
    fs::create_dir_all(&directory).ok()?;
    let mut output = NamedTempFile::new_in(directory).ok()?;
    icon.write_ico(&mut output).ok()?;
    output.persist(&path).ok()?;
    Some(path)
}

fn read_icon(program: &Path) -> Option<ExtractedIcon> {
    // An updater may truncate the original executable. Do not map it in place.
    let mut bytes = Vec::new();
    File::open(program)
        .ok()?
        .take(EXE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > EXE_LIMIT {
        return None;
    }
    let extractor = IconExtractor::from_bytes(bytes).ok()?;
    // The extractor copies every group's payload before returning the selected
    // icon. Check the declared aggregate size before any payloads are copied.
    let groups = extractor.list_group_icons().ok()?;
    let total = groups
        .iter()
        .flat_map(|group| group.images())
        .map(|image| u64::from(image.bytes_in_resource()))
        .try_fold(0, |total, size| {
            let total = total + size;
            (total <= ICON_DATA_LIMIT).then_some(total)
        })?;
    if total == 0 {
        return None;
    }
    extractor.icon_by_index(0).ok()
}
