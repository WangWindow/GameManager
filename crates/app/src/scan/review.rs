//! Reviewing scan candidates and producing import requests.

use std::collections::HashSet;
use std::io;

use super::Candidate;
use gamemanager_core::{Game, NewGame, invalid};

/// Transient review state. Dropping this value never writes to the library.
pub struct ReviewRow {
    pub candidate: Candidate,
    pub selected: bool,
    /// Index into candidate.entries, rechecked when producing import requests.
    pub entry: usize,
    /// At least one input is already imported; these rows cannot be reimported.
    pub duplicate: bool,
}

impl ReviewRow {
    /// Selects new candidates by default and disables already-imported games.
    pub fn preview(candidates: Vec<Candidate>, games: &[Game]) -> Vec<Self> {
        let known: HashSet<_> = games.iter().map(|game| game.target.path()).collect();
        candidates
            .into_iter()
            .map(|candidate| {
                let duplicate = candidate
                    .entries
                    .iter()
                    .any(|entry| known.contains(entry.path()));
                Self {
                    candidate,
                    selected: !duplicate,
                    entry: 0,
                    duplicate,
                }
            })
            .collect()
    }

    /// Creates import requests for the selected subset and alternate entries.
    ///
    /// # Errors
    ///
    /// Returns an error if review state refers to an entry that no longer exists
    /// in its candidate. The library revalidates files when importing.
    pub fn imports(rows: &[Self]) -> io::Result<Vec<NewGame>> {
        rows.iter()
            .filter(|row| row.selected && !row.duplicate)
            .map(|row| {
                let target = row
                    .candidate
                    .entries
                    .get(row.entry)
                    .ok_or_else(|| invalid("invalid scan selection"))?;
                let mut game = NewGame::from_target(row.candidate.title.clone(), target.clone());
                game.root = Some(row.candidate.root.clone());
                Ok(game)
            })
            .collect()
    }
}
