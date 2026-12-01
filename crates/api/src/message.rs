//! The complete request/response vocabulary at the application boundary.

use std::path::PathBuf;

use crate::model::{
    ComponentAction, ComponentSummary, GameDraft, LaunchOutcome, PythonSummary, ScanRequest,
    ScanSelection, Snapshot, WinePrefixSummary, WineSummary,
};
use gamemanager_config::Preferences;
use gamemanager_core::Component;

/// User-visible intents. Presentation sends messages; it never calls services.
#[derive(Clone, Debug)]
pub enum Message {
    Snapshot,
    AddGame(GameDraft),
    UpdateGame {
        id: u64,
        draft: GameDraft,
    },
    RemoveGame {
        id: u64,
    },
    /// Permanently deletes an unused profile directory.
    RemoveOrphanProfile {
        id: u64,
    },
    Launch {
        id: u64,
    },
    Scan(ScanRequest),
    Import(Vec<ScanSelection>),
    Component {
        component: Component,
        action: ComponentAction,
    },
    /// Initializes or repairs the default Wine prefix.
    PrepareWine,
    /// Initializes or repairs a named Wine prefix.
    PrepareWinePrefix {
        id: String,
    },
    /// Hands off to UMU, using Wine Configuration when `program` is omitted.
    RunWineTool {
        id: Option<String>,
        program: Option<PathBuf>,
    },
    InstallPython,
    ClearLog,
    SavePreferences(Preferences),
}

impl Message {
    /// Stable label for logs and diagnostics, without user data.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Snapshot => "Snapshot",
            Self::AddGame(_) => "AddGame",
            Self::UpdateGame { .. } => "UpdateGame",
            Self::RemoveGame { .. } => "RemoveGame",
            Self::RemoveOrphanProfile { .. } => "RemoveOrphanProfile",
            Self::Launch { .. } => "Launch",
            Self::Scan(_) => "Scan",
            Self::Import(_) => "Import",
            Self::Component { .. } => "Component",
            Self::PrepareWine => "PrepareWine",
            Self::PrepareWinePrefix { .. } => "PrepareWinePrefix",
            Self::RunWineTool { .. } => "RunWineTool",
            Self::InstallPython => "InstallPython",
            Self::ClearLog => "ClearLog",
            Self::SavePreferences(_) => "SavePreferences",
        }
    }
}

/// Results corresponding to [`Message`] variants.
#[derive(Clone, Debug)]
pub enum Event {
    Snapshot(Box<Snapshot>),
    GameSaved {
        id: u64,
    },
    GameRemoved {
        id: u64,
    },
    OrphanProfileRemoved {
        id: u64,
    },
    Launched {
        title: String,
        outcome: LaunchOutcome,
    },
    Scanned(Vec<crate::model::ScanCandidate>),
    Imported {
        count: usize,
    },
    ComponentChanged(ComponentSummary),
    WinePrepared(WineSummary),
    WinePrefixPrepared(WinePrefixSummary),
    WineToolStarted,
    PythonInstalled(PythonSummary),
    LogCleared,
    PreferencesSaved(Preferences),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_kinds_are_stable_for_logs_and_metrics() {
        assert_eq!(Message::Snapshot.kind(), "Snapshot");
        assert_eq!(Message::RemoveGame { id: 1 }.kind(), "RemoveGame");
        assert_eq!(Message::Launch { id: 1 }.kind(), "Launch");
        assert_eq!(Message::PrepareWine.kind(), "PrepareWine");
        assert_eq!(Message::ClearLog.kind(), "ClearLog");
    }
}
