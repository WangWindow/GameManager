//! The complete request/response vocabulary at the application boundary.

use std::path::PathBuf;

use crate::model::{
    ComponentAction, ComponentSummary, GameDraft, ProfileSummary, PythonSummary, ScanRequest,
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
    /// Permanently deletes an unlinked profile directory.
    RemoveOrphanProfile {
        profile_id: String,
    },
    /// Lists active and unused profiles, including their apparent sizes.
    ListProfiles,
    Scan(ScanRequest),
    Import(Vec<ScanSelection>),
    /// Imports files or package directories chosen directly, such as by a drop.
    ImportPaths(Vec<PathBuf>),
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
    /// Permanently deletes an unlinked, idle named Wine prefix.
    RemoveWinePrefix {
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
            Self::ListProfiles => "ListProfiles",
            Self::Scan(_) => "Scan",
            Self::Import(_) => "Import",
            Self::ImportPaths(_) => "ImportPaths",
            Self::Component { .. } => "Component",
            Self::PrepareWine => "PrepareWine",
            Self::PrepareWinePrefix { .. } => "PrepareWinePrefix",
            Self::RemoveWinePrefix { .. } => "RemoveWinePrefix",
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
        profile_id: String,
    },
    ProfilesListed(Vec<ProfileSummary>),
    Scanned(Vec<crate::model::ScanCandidate>),
    Imported {
        count: usize,
    },
    /// Outcome of directly selected paths; unimportable inputs are counted, not
    /// treated as errors.
    PathsImported {
        added: usize,
        duplicates: usize,
        skipped: usize,
    },
    ComponentChanged(ComponentSummary),
    WinePrepared(WineSummary),
    WinePrefixPrepared(WinePrefixSummary),
    WinePrefixRemoved {
        id: String,
    },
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
        assert_eq!(
            Message::RemoveOrphanProfile {
                profile_id: "00000000-0000-4000-8000-000000000001".into()
            }
            .kind(),
            "RemoveOrphanProfile"
        );
        assert_eq!(Message::ListProfiles.kind(), "ListProfiles");
        assert_eq!(
            Message::ImportPaths(vec!["/tmp".into()]).kind(),
            "ImportPaths"
        );
        assert_eq!(Message::PrepareWine.kind(), "PrepareWine");
        assert_eq!(Message::ClearLog.kind(), "ClearLog");
        assert_eq!(
            Message::RemoveWinePrefix {
                id: "adventure".into()
            }
            .kind(),
            "RemoveWinePrefix"
        );
    }
}
