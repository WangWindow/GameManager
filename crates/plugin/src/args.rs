//! Command argument construction and placeholder interpolation.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::Path;

use gamemanager_core::Game;

pub(super) fn path_argument(prefix: &str, path: &Path) -> OsString {
    let mut value = OsString::from(prefix);
    value.push(path);
    value
}

/// Substitutes once inside each argument, preserving non-UTF-8 input bytes.
pub(super) fn interpolate(argument: &str, game: &Game) -> OsString {
    let mut result = Vec::new();
    let mut rest = argument;
    while let Some(index) = rest.find("${") {
        result.extend_from_slice(&rest.as_bytes()[..index]);
        rest = &rest[index..];
        if let Some(tail) = rest.strip_prefix("${game_path}") {
            result.extend_from_slice(game.target.path().as_os_str().as_bytes());
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("${game_name}") {
            result.extend_from_slice(game.title.as_bytes());
            rest = tail;
        } else {
            result.push(b'$');
            rest = &rest[1..];
        }
    }
    result.extend_from_slice(rest.as_bytes());
    OsString::from_vec(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamemanager_core::{Game, LaunchTarget};
    use std::ffi::OsString;
    use std::path::PathBuf;

    fn game(program: &str, input: PathBuf, title: &str) -> Game {
        Game {
            id: 1,
            title: title.into(),
            root: "/game".into(),
            target: LaunchTarget::External {
                program: program.into(),
                input,
            },
            arguments: Vec::new(),
            cover: None,
            wine_prefix: None,
        }
    }

    #[test]
    fn placeholders_expand_once_and_unknown_tokens_are_literal() {
        let mut game = game("runner", "/game/input".into(), "Example");
        assert_eq!(
            interpolate("--file=${game_path}", &game),
            OsString::from("--file=/game/input")
        );
        assert_eq!(
            interpolate("${game_name}", &game),
            OsString::from("Example")
        );
        assert_eq!(
            interpolate("${unknown}", &game),
            OsString::from("${unknown}")
        );
        game.title = "${game_path}".into();
        assert_eq!(
            interpolate("${game_name}", &game),
            OsString::from("${game_path}")
        );
    }

    #[test]
    fn non_utf8_paths_keep_their_bytes() {
        let path = PathBuf::from(OsString::from_vec(b"/game/\xff".to_vec()));
        let game = game("runner", path, "Example");
        assert_eq!(
            interpolate("${game_path}", &game).into_vec(),
            b"/game/\xff".to_vec()
        );
    }

    #[test]
    fn prefixed_path_arguments_are_os_strings() {
        assert_eq!(
            path_argument("--user-data-dir=", Path::new("/profile")),
            OsString::from("--user-data-dir=/profile")
        );
    }
}
