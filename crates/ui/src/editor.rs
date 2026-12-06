//! The pass-1 game draft used by the CPUI editor dialog.

use std::path::PathBuf;

use gamemanager_api::{GameDraft, GameSummary, RunnerKind};

/// One editable game record. Fields stay as text until the application validates.
pub(crate) struct EditorForm {
    pub(crate) id: Option<u64>,
    pub(crate) title: String,
    pub(crate) entry: String,
    pub(crate) root: String,
    pub(crate) command: String,
    pub(crate) arguments: String,
    pub(crate) runner: RunnerKind,
    /// True once the user picks a runner, or for an existing game.
    pub(crate) runner_changed: bool,
    /// Kept unchanged: pass 1 has no cover editor.
    pub(crate) cover: Option<PathBuf>,
    /// Kept unchanged: pass 1 has no Wine prefix picker.
    pub(crate) wine_prefix: Option<String>,
    /// A moved or missing entry that should be resolved in this editor.
    pub(crate) recovery_missing: Option<PathBuf>,
}

impl EditorForm {
    /// A blank draft for a new game. The runner is inferred until it is changed.
    pub(crate) fn new() -> Self {
        Self {
            id: None,
            title: String::new(),
            entry: String::new(),
            root: String::new(),
            command: String::new(),
            arguments: String::new(),
            runner: RunnerKind::Native,
            runner_changed: false,
            cover: None,
            wine_prefix: None,
            recovery_missing: None,
        }
    }

    /// A draft that preserves every pass-1 field of an existing game.
    pub(crate) fn from_game(game: &GameSummary) -> Self {
        Self {
            id: Some(game.id),
            title: game.title.clone(),
            entry: game.entry.to_string_lossy().into_owned(),
            root: game.root.to_string_lossy().into_owned(),
            command: game
                .command
                .as_ref()
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_default(),
            arguments: game.arguments.join("\n"),
            runner: game.runner,
            runner_changed: true,
            cover: game.cover.clone(),
            wine_prefix: game.wine_prefix.clone(),
            recovery_missing: None,
        }
    }

    /// The message payload for `AddGame` or `UpdateGame`.
    pub(crate) fn draft(&self) -> GameDraft {
        GameDraft {
            title: self.title.trim().to_owned(),
            root: path_field(&self.root),
            entry: PathBuf::from(self.entry.trim()),
            runner: self.runner,
            explicit_runner: self.id.is_some() || self.runner_changed,
            command: path_field(&self.command),
            arguments: argument_lines(&self.arguments),
            cover: self.cover.clone(),
            wine_prefix: (self.runner == RunnerKind::Umu)
                .then(|| self.wine_prefix.clone())
                .flatten(),
        }
    }
}

/// One literal argument per line, preserving empty and padded lines.
pub(crate) fn argument_lines(value: &str) -> Vec<String> {
    if value.is_empty() {
        Vec::new()
    } else {
        value.split('\n').map(str::to_owned).collect()
    }
}

/// A blank path stays `None`; whitespace around a real path is trimmed.
pub(crate) fn path_field(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> GameSummary {
        GameSummary {
            id: 7,
            title: "Example".into(),
            root: PathBuf::from("/games/Example"),
            entry: PathBuf::from("/games/Example/game.exe"),
            runner: RunnerKind::Umu,
            command: None,
            arguments: vec!["--quick".into(), "two words".into()],
            cover: Some(PathBuf::from("/games/cover.png")),
            cover_image: None,
            profile: PathBuf::from("/data/profiles/7"),
            needs_setup: false,
            wine_prefix: Some("default".into()),
        }
    }

    #[test]
    fn new_games_keep_the_inferred_runner_until_the_select_changes() {
        let form = EditorForm::new();
        let draft = form.draft();
        assert!(!draft.explicit_runner);
        assert_eq!(draft.runner, RunnerKind::Native);
        assert!(draft.cover.is_none());
        assert!(draft.wine_prefix.is_none());
    }

    #[test]
    fn changing_the_runner_makes_it_explicit() {
        let mut form = EditorForm::new();
        form.runner = RunnerKind::External;
        form.runner_changed = true;
        assert!(form.draft().explicit_runner);
    }

    #[test]
    fn existing_games_preserve_runner_cover_prefix_and_fields() {
        let game = sample();
        let form = EditorForm::from_game(&game);
        let draft = form.draft();
        assert_eq!(draft.title, "Example");
        assert_eq!(draft.entry, PathBuf::from("/games/Example/game.exe"));
        assert_eq!(draft.root, Some(PathBuf::from("/games/Example")));
        assert_eq!(draft.runner, RunnerKind::Umu);
        assert!(draft.explicit_runner);
        assert_eq!(draft.cover, Some(PathBuf::from("/games/cover.png")));
        assert_eq!(draft.wine_prefix.as_deref(), Some("default"));
        assert_eq!(draft.arguments, ["--quick", "two words"]);
    }

    #[test]
    fn a_non_umu_runner_drops_the_wine_prefix() {
        let mut form = EditorForm::from_game(&sample());
        form.runner = RunnerKind::Native;
        assert!(form.draft().wine_prefix.is_none());
    }

    #[test]
    fn argument_lines_preserve_empty_and_padded_lines() {
        assert!(argument_lines("").is_empty());
        assert_eq!(
            argument_lines("--one\n\n  padded  \n"),
            ["--one", "", "  padded  ", ""]
        );
    }

    #[test]
    fn path_fields_trim_and_reject_blank_values() {
        assert_eq!(path_field(""), None);
        assert_eq!(path_field("   "), None);
        assert_eq!(
            path_field(" /games/Example "),
            Some(PathBuf::from("/games/Example"))
        );
    }
}
