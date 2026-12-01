//! UMU command preparation and environment isolation.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use crate::component;
use gamemanager_core::{Component, Game};
use gamemanager_log as logging;
use gamemanager_sandbox::LaunchContext;

/// Environment variables that would change UMU's selected Proton or runtime.
const INHERITED_KEYS: [&str; 12] = [
    "PROTONPATH",
    "PROTON_VERB",
    "GAMEID",
    "STORE",
    "RUNTIMEPATH",
    "UMU_NO_PROTON",
    "UMU_NO_RUNTIME",
    "WINEARCH",
    "STEAM_COMPAT_LIBRARY_PATHS",
    "STEAM_COMPAT_CLIENT_INSTALL_PATH",
    "STEAM_COMPAT_INSTALL_PATH",
    "STEAM_COMPAT_DATA_PATH",
];

/// Builds the safe `umu-run` command shared by games, prefixes, and Wine tools.
///
/// The shared Proton runtime directory is created on demand, and inherited
/// launch variables are removed before the required values are set so a caller
/// can never redirect UMU to another Proton or runtime.
pub(super) fn launcher(
    root: &Path,
    prefix: &Path,
    program: &Path,
    gameid: &str,
) -> io::Result<Command> {
    let directory = Component::Umu.directory(root);
    let shared = directory.join("runtime");
    fs::create_dir_all(&shared)?;
    let mut command = Command::new(gamemanager_config::python_path(root));
    command
        .args(["-I", "-B"])
        .arg(directory.join("umu-run"))
        .arg(program);
    for key in INHERITED_KEYS {
        command.env_remove(key);
    }
    command
        .env("WINEPREFIX", prefix)
        .env("GAMEID", gameid)
        .env("UMU_FOLDERS_PATH", shared);
    Ok(command)
}

pub(super) fn prepare(game: &Game, context: &LaunchContext) -> io::Result<Command> {
    component::require(Component::Umu, &context.root)?;
    if !crate::wine::prefix_ready(&context.wine_prefix) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the selected Wine prefix is not ready; create it in Settings > Components > UMU",
        ));
    }
    logging::debug!(
        "UMU game id={} named_prefix={:?} prefix={}",
        game.id,
        game.wine_prefix,
        context.wine_prefix.display()
    );
    launcher(
        &context.root,
        &context.wine_prefix,
        game.target.path(),
        &format!("gm-{}", game.id),
    )
}
