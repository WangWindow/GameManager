//! NW.js command preparation and HTML wrapper packages.

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::NamedTempFile;

use gamemanager_core::NwjsEntry;
use gamemanager_core::{Component, Game, invalid};
use gamemanager_sandbox::LaunchContext;

use crate::component;

pub fn prepare(game: &Game, entry: &NwjsEntry, context: &LaunchContext) -> io::Result<Command> {
    // Chromium appends this singleton socket beneath TMPDIR. Linux sockaddr_un
    // allows 108 bytes including the terminating NUL.
    let temporary = context.profile.join("tmp");
    if temporary.as_os_str().as_bytes().len() + b"/io.nwjs.XXXXXX/SingletonSocket".len() >= 108 {
        return Err(invalid(
            "NW.js temporary path is too long for a Unix socket; use a shorter XDG_DATA_HOME",
        ));
    }
    component::require(&context.root)?;
    let app = match entry {
        NwjsEntry::Package { root } => root.clone(),
        NwjsEntry::Html { document } => html_package(game, document, &context.profile)?,
    };
    let mut command = Command::new(Component::Nwjs.directory(&context.root).join("nw"));
    command.arg(app);
    let data = context.profile.join("nw-user-data");
    let crashes = context.profile.join("nw-crashes");
    fs::create_dir_all(&data)?;
    fs::create_dir_all(&crashes)?;
    command
        .arg(path_argument("--user-data-dir=", &data))
        .arg(path_argument("--crash-dumps-dir=", &crashes))
        .env("BREAKPAD_DUMP_LOCATION", crashes);
    Ok(command)
}

fn path_argument(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path);
    value
}

/// A real package preserves Node access for standalone HTML and RPG Maker.
/// Only the app-owned profile is modified. The game tree is referenced by a
/// symlink, not copied or made read-only.
fn html_package(game: &Game, document: &Path, profile: &Path) -> io::Result<PathBuf> {
    let relative = document
        .strip_prefix(&game.root)
        .map_err(|_| invalid("HTML entry is outside its game directory"))?;
    let wrapper = profile.join("nw-package");
    fs::create_dir_all(&wrapper)?;
    let link = wrapper.join("game");
    match fs::symlink_metadata(&link) {
        Ok(meta) if meta.file_type().is_symlink() => {
            if fs::read_link(&link)? != game.root {
                fs::remove_file(&link)?;
                unix_fs::symlink(&game.root, &link)?;
            }
        }
        Ok(_) => {
            return Err(invalid("NW.js wrapper contains an unexpected game path"));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            unix_fs::symlink(&game.root, &link)?
        }
        Err(error) => return Err(error),
    }
    let mut encoded = String::from("game/");
    for byte in relative.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(byte) {
            encoded.push(*byte as char);
        } else {
            use std::fmt::Write as _;
            write!(encoded, "%{byte:02X}").expect("writing into a String cannot fail");
        }
    }
    let manifest =
        serde_json::json!({ "name": format!("gamemanager-{}", game.id), "main": encoded });
    let mut file = NamedTempFile::new_in(&wrapper)?;
    serde_json::to_writer(&mut file, &manifest).map_err(io::Error::other)?;
    file.flush()?;
    file.persist(wrapper.join("package.json"))
        .map_err(|error| error.error)?;
    Ok(wrapper)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixed_path_arguments_are_os_strings() {
        assert_eq!(
            path_argument("--user-data-dir=", Path::new("/profile")),
            OsString::from("--user-data-dir=/profile")
        );
    }
}
