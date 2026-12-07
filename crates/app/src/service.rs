//! Application service: the single implementation of the UI-facing API.

use std::io;
use std::path::{Path, PathBuf};

use gamemanager_api::{
    ApiError, ComponentAction, ComponentSummary, Context, Event, GameDraft, GameSummary,
    LaunchError, LaunchExitCallback, LaunchReport, Message, OperationProgress, ProfileSummary,
    PythonSummary, ScanCandidate, ScanEntry, ScanRequest, ScanSelection, Snapshot,
    WinePrefixSummary, WineSummary,
};
use gamemanager_config::{DEFINITIONS, Paths};
use gamemanager_core::{
    Component, Game, LaunchTarget, NewGame, RunnerKind, invalid, validate_game_prefix,
};
use gamemanager_log as logging;
use gamemanager_plugin::{self as plugin, Registry};

use crate::covers;
use crate::library::Library;
use crate::scan;

mod launch;

/// One application instance shared by the CLI and the desktop UI.
#[derive(Clone, Debug)]
pub struct Service {
    library: Library,
    runners: Registry,
}

impl Service {
    pub fn new(root: PathBuf) -> Self {
        Self {
            library: Library::new(root),
            runners: Registry::new(),
        }
    }

    pub fn root(&self) -> &Path {
        self.library.root()
    }

    /// Reads the persisted diagnostic level before the logger is initialized.
    pub fn log_level(&self) -> io::Result<gamemanager_log::Level> {
        Ok(self.library.preferences()?.log_level)
    }

    fn snapshot(&self) -> Result<Snapshot, ApiError> {
        logging::debug!("loading library snapshot");
        let games = self.library.list()?;
        let preferences = self.library.preferences()?;
        let components = self.component_summaries();
        let wine = self.wine_summary();
        let wine_list = self.wine_list()?;
        let games: Vec<GameSummary> = games
            .into_iter()
            .map(|game| {
                let wine_ready = game.wine_prefix.as_ref().map_or(wine.ready, |id| {
                    wine_list
                        .iter()
                        .any(|prefix| prefix.id == *id && prefix.ready)
                });
                summary(&self.library, &components, wine_ready, game)
            })
            .collect();
        logging::debug!(
            "snapshot loaded: games={} components={} wine_ready={}",
            games.len(),
            components.len(),
            wine.ready
        );
        Ok(Snapshot {
            games,
            components,
            wine,
            wine_list,
            python: self.python_summary(),
            preferences,
            data_root: self.library.root().to_path_buf(),
            log_path: gamemanager_log::current_path()
                .unwrap_or_else(|| gamemanager_log::log_path(self.library.root())),
        })
    }

    fn component_summaries(&self) -> Vec<ComponentSummary> {
        Component::ALL
            .into_iter()
            .map(|component| {
                let installed = gamemanager_plugin::installed(component, self.library.root());
                let (version, error) = match installed {
                    Ok(version) => (version, None),
                    Err(error) => (None, Some(error.to_string())),
                };
                ComponentSummary {
                    component,
                    version,
                    error,
                    directory: component.directory(self.library.root()),
                }
            })
            .collect()
    }

    fn wine_summary(&self) -> WineSummary {
        WineSummary {
            directory: gamemanager_plugin::wine_prefix(self.library.root()),
            ready: gamemanager_plugin::wine_ready(self.library.root()),
        }
    }

    fn python_summary(&self) -> PythonSummary {
        let root = self.root();
        PythonSummary {
            directory: Paths::new(root.to_path_buf()).python(),
            interpreter: gamemanager_config::python_path(root),
            version: DEFINITIONS.python.version.clone(),
            uv_version: DEFINITIONS.python.uv_version.clone(),
            ready: plugin::managed_python_ready(root),
        }
    }

    fn wine_list(&self) -> io::Result<Vec<WinePrefixSummary>> {
        Ok(plugin::wine_list(self.root())?
            .into_iter()
            .map(|(id, directory, ready)| WinePrefixSummary {
                id,
                directory,
                ready,
            })
            .collect())
    }

    fn prepare_wine_prefix(&self, id: String) -> Result<Event, ApiError> {
        plugin::prepare_wine_prefix(self.root(), Some(&id))?;
        let directory = plugin::wine_prefix_path(self.root(), Some(&id))?;
        Ok(Event::WinePrefixPrepared(WinePrefixSummary {
            id,
            ready: plugin::prefix_ready(&directory),
            directory,
        }))
    }

    fn validate_prefix_selection(&self, game: &NewGame) -> io::Result<()> {
        validate_game_prefix(game.target.kind(), game.wine_prefix.as_deref())?;
        if let Some(id) = game.wine_prefix.as_deref()
            && !self.wine_list()?.iter().any(|prefix| prefix.id == id)
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("Wine prefix '{id}' was not found"),
            ));
        }
        Ok(())
    }

    fn prepare_wine(&self) -> Result<Event, ApiError> {
        logging::info!("preparing shared Wine prefix");
        gamemanager_plugin::prepare_wine(self.library.root())?;
        let wine = self.wine_summary();
        logging::info!("shared Wine prefix ready at {}", wine.directory.display());
        Ok(Event::WinePrepared(wine))
    }

    fn add_game(&self, draft: GameDraft) -> Result<u64, ApiError> {
        logging::debug!(
            "adding game title={:?} runner={:?} entry={}",
            draft.title,
            draft.runner,
            draft.entry.display()
        );
        let new = prepare(draft)?;
        self.validate_prefix_selection(&new)?;
        let added = self.library.add(vec![new])?;
        let id = added
            .first()
            .map(|game| game.id)
            .ok_or_else(|| ApiError::new("entry is already in the library"))?;
        logging::info!("added game id={id}");
        Ok(id)
    }

    fn update_game(&self, id: u64, draft: GameDraft) -> Result<u64, ApiError> {
        logging::debug!("updating game id={id} title={:?}", draft.title);
        let new = prepare(draft)?;
        self.validate_prefix_selection(&new)?;
        self.library.update(id, new)?;
        logging::info!("updated game id={id}");
        Ok(id)
    }

    fn scan(&self, request: ScanRequest) -> Result<Event, ApiError> {
        logging::info!(
            "scan directory={} depth={} preferred={:?}",
            request.directory.display(),
            request.options.depth,
            request.options.preferred
        );
        request.options.validate()?;
        let candidates = scan::scan(&request.directory, &request.options)?;
        logging::info!("scan found {} candidates", candidates.len());
        let rows = scan::ReviewRow::preview(candidates, &self.library.list()?);
        Ok(Event::Scanned(
            rows.into_iter()
                .map(|row| ScanCandidate {
                    title: row.candidate.title,
                    root: row.candidate.root,
                    duplicate: row.duplicate,
                    entries: row
                        .candidate
                        .entries
                        .into_iter()
                        .map(|target| ScanEntry {
                            runner: target.kind(),
                            path: target.path().to_path_buf(),
                            target,
                        })
                        .collect(),
                })
                .collect(),
        ))
    }

    fn import(&self, selections: Vec<ScanSelection>) -> Result<usize, ApiError> {
        logging::info!("importing {} selected candidates", selections.len());
        let mut entries = Vec::new();
        for selection in selections {
            let Some(entry) = selection.candidate.entries.get(selection.entry) else {
                return Err(ApiError::new("invalid scan selection"));
            };
            let mut new =
                NewGame::from_target(selection.candidate.title.clone(), entry.target.clone());
            new.root = Some(selection.candidate.root.clone());
            entries.push(new);
        }
        let count = self.library.add(entries)?.len();
        logging::info!("imported {count} games");
        Ok(count)
    }

    /// Imports directly selected files, package directories, manifests, and HTML
    /// pages. Unrecognized inputs are reported as skipped instead of failing the
    /// batch; storage failures remain normal errors.
    fn import_paths(&self, paths: Vec<PathBuf>) -> Result<Event, ApiError> {
        logging::info!("importing {} selected paths", paths.len());
        let mut entries = Vec::new();
        let mut skipped = 0usize;
        for path in paths {
            match LaunchTarget::detect(&path) {
                Ok(Some(target)) if persistable(&target) => {
                    entries.push(NewGame::from_target(suggested_title(&target), target));
                }
                Ok(Some(_)) => {
                    logging::debug!(
                        "skipping non-UTF-8 path {} because library storage is UTF-8",
                        path.display()
                    );
                    skipped += 1;
                }
                Ok(None) => {
                    logging::debug!("skipping unrecognized path {}", path.display());
                    skipped += 1;
                }
                Err(error) => {
                    logging::debug!("skipping unreadable path {}: {error}", path.display());
                    skipped += 1;
                }
            }
        }
        let recognized = entries.len();
        let added = self.library.add(entries)?.len();
        let duplicates = recognized - added;
        logging::info!("imported paths: added={added} duplicates={duplicates} skipped={skipped}");
        Ok(Event::PathsImported {
            added,
            duplicates,
            skipped,
        })
    }

    /// Lists active and unused profiles with apparent sizes. This is the only
    /// request that walks profile contents, keeping normal snapshots cheap.
    fn list_profiles(&self) -> Result<Event, ApiError> {
        logging::info!("listing profiles");
        let games = self.library.list()?;
        let profiles: Vec<ProfileSummary> = self.library.profiles(&games)?;
        logging::debug!("listed {} profiles", profiles.len());
        Ok(Event::ProfilesListed(profiles))
    }

    fn component(
        &self,
        component: Component,
        action: ComponentAction,
        progress: &mut dyn FnMut(OperationProgress),
    ) -> Result<Event, ApiError> {
        logging::info!("component action {:?} {}", action, component.key());
        let root = self.library.root();
        match action {
            ComponentAction::Install => plugin::install_with_progress(component, root, progress)?,
            ComponentAction::Update => plugin::update_with_progress(component, root, progress)?,
            ComponentAction::Remove => gamemanager_plugin::remove(component, root)?,
        }
        let summary = self
            .component_summaries()
            .into_iter()
            .find(|summary| summary.component == component)
            .ok_or_else(|| ApiError::new("component status is unavailable"))?;
        logging::info!(
            "component {} version={:?}",
            component.key(),
            summary.version
        );
        Ok(Event::ComponentChanged(summary))
    }
}

impl Context for Service {
    fn dispatch(&self, message: Message) -> Result<Event, ApiError> {
        self.dispatch_with_progress(message, &mut |_| {})
    }

    fn launch(
        &self,
        id: u64,
        on_exit: Option<LaunchExitCallback>,
    ) -> Result<LaunchReport, LaunchError> {
        logging::debug!("request Launch");
        let result = self.launch_game(id, on_exit);
        if let Err(error) = &result {
            logging::error!("Launch failed: {error}");
        }
        result
    }

    fn dispatch_with_progress(
        &self,
        message: Message,
        progress: &mut dyn FnMut(OperationProgress),
    ) -> Result<Event, ApiError> {
        let kind = message.kind();
        logging::debug!("request {kind}");
        let result = match message {
            Message::Snapshot => self.snapshot().map(Box::new).map(Event::Snapshot),
            Message::AddGame(draft) => self.add_game(draft).map(|id| Event::GameSaved { id }),
            Message::UpdateGame { id, draft } => self
                .update_game(id, draft)
                .map(|id| Event::GameSaved { id }),
            Message::RemoveGame { id } => {
                self.library.remove(id)?;
                logging::info!("removed game id={id}");
                Ok(Event::GameRemoved { id })
            }
            Message::RemoveOrphanProfile { profile_id } => self
                .library
                .remove_orphan_profile(&profile_id)
                .map(|()| {
                    logging::info!("removed unlinked profile {profile_id}");
                    Event::OrphanProfileRemoved { profile_id }
                })
                .map_err(ApiError::from),
            Message::ListProfiles => self.list_profiles(),
            Message::Scan(request) => self.scan(request),
            Message::Import(selections) => self
                .import(selections)
                .map(|count| Event::Imported { count }),
            Message::ImportPaths(paths) => self.import_paths(paths),
            Message::Component { component, action } => self.component(component, action, progress),
            Message::PrepareWine => {
                progress(OperationProgress::Working {
                    label: "Preparing Wine prefix",
                });
                self.prepare_wine()
            }
            Message::PrepareWinePrefix { id } => {
                progress(OperationProgress::Working {
                    label: "Preparing Wine prefix",
                });
                self.prepare_wine_prefix(id)
            }
            Message::RemoveWinePrefix { id } => {
                let tombstone = {
                    let _component =
                        plugin::component_lock(&Paths::new(self.root().to_path_buf()).runtimes())?;
                    let _profile = crate::library::profile_use::ProfileUse::lock(self.root())?;
                    self.library.remove_wine_prefix(&id, || {
                        plugin::stage_wine_prefix_removal(self.root(), &id)
                    })?
                };
                plugin::finish_wine_prefix_removal(&tombstone)?;
                logging::info!("removed Wine prefix {id}");
                Ok(Event::WinePrefixRemoved { id })
            }
            Message::RunWineTool { id, program } => {
                // Fence the spawn against concurrent prefix deletion.
                let _profile = crate::library::profile_use::ProfileUse::lock(self.root())?;
                plugin::start_wine_tool(self.root(), id.as_deref(), program.as_deref())
                    .map(|()| Event::WineToolStarted)
                    .map_err(ApiError::from)
            }
            Message::InstallPython => {
                plugin::install_managed_python_with_progress(self.root(), progress)
                    .map(|()| Event::PythonInstalled(self.python_summary()))
                    .map_err(ApiError::from)
            }
            Message::ClearLog => {
                gamemanager_log::clear()?;
                Ok(Event::LogCleared)
            }
            Message::SavePreferences(preferences) => {
                preferences.scan.validate()?;
                self.library.set_preferences(preferences.clone())?;
                gamemanager_log::set_level(preferences.log_level);
                logging::debug!("preferences saved; log_level={}", preferences.log_level);
                Ok(Event::PreferencesSaved(preferences))
            }
        };
        if let Err(error) = &result {
            logging::error!("{kind} failed: {error}");
        }
        result
    }
}

/// Library storage is UTF-8; a non-UTF-8 canonical path cannot be persisted, so
/// importing it would poison the whole transactional batch.
fn persistable(target: &LaunchTarget) -> bool {
    target.path().to_str().is_some() && target.directory().to_str().is_some()
}

fn suggested_title(target: &LaunchTarget) -> String {
    let title = GameSummary::title_for(target.path());
    if title.trim().is_empty() {
        "Untitled game".to_owned()
    } else {
        title
    }
}

fn prepare(draft: GameDraft) -> io::Result<NewGame> {
    let target = if draft.explicit_runner {
        target_for(&draft)?
    } else {
        LaunchTarget::detect(&draft.entry)?.ok_or_else(|| invalid("unrecognized input"))?
    };
    Ok(NewGame {
        title: draft.title,
        root: draft.root,
        target,
        arguments: draft.arguments,
        cover: draft.cover,
        wine_prefix: draft.wine_prefix,
    })
}

fn target_for(draft: &GameDraft) -> io::Result<LaunchTarget> {
    match draft.runner {
        RunnerKind::Native => Ok(LaunchTarget::Native {
            program: draft.entry.clone(),
        }),
        RunnerKind::Umu => Ok(LaunchTarget::Umu {
            program: draft.entry.clone(),
        }),
        RunnerKind::External => Ok(LaunchTarget::External {
            program: draft
                .command
                .clone()
                .filter(|command| !command.as_os_str().is_empty())
                .ok_or_else(|| invalid("external command is required"))?,
            input: draft.entry.clone(),
        }),
        RunnerKind::Nwjs => match LaunchTarget::detect(&draft.entry)? {
            Some(target @ LaunchTarget::Nwjs { .. }) => Ok(target),
            _ => Err(invalid(
                "NW.js entry must be a package directory, package.json, or an HTML file",
            )),
        },
    }
}

fn summary(
    library: &Library,
    components: &[ComponentSummary],
    wine_ready: bool,
    game: Game,
) -> GameSummary {
    let (entry, command) = match &game.target {
        LaunchTarget::External { program, input } => (input.clone(), Some(program.clone())),
        target => (target.path().to_path_buf(), None),
    };
    let needs_component = match game.target.kind() {
        RunnerKind::Nwjs => Some(Component::Nwjs),
        RunnerKind::Umu => Some(Component::Umu),
        _ => None,
    };
    let missing_component = needs_component.is_some_and(|component| {
        !components
            .iter()
            .any(|status| status.component == component && status.version.is_some())
    });
    let missing_wine = game.target.kind() == RunnerKind::Umu && !wine_ready;
    let needs_setup = missing_component || missing_wine;
    let cover_image = covers::discover(&game, library.root());
    GameSummary {
        id: game.id,
        title: game.title,
        root: game.root,
        entry,
        runner: game.target.kind(),
        command,
        arguments: game.arguments,
        profile_id: game.profile_id.clone(),
        cover: game.cover,
        cover_image,
        profile: library.profile(&game.profile_id),
        needs_setup,
        wine_prefix: game.wine_prefix,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::profile_use::ProfileUse;

    #[test]
    fn wine_prefix_removal_waits_for_the_profile_use_fence() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("data");
        let prefix = root.join("wine-prefixes/adventure");
        std::fs::create_dir_all(prefix.join("drive_c")).unwrap();
        std::fs::write(prefix.join("system.reg"), "prefix").unwrap();
        let service = std::sync::Arc::new(Service::new(root.clone()));
        let fence = ProfileUse::lock(&root).unwrap();

        let worker = {
            let service = service.clone();
            std::thread::spawn(move || {
                service.dispatch(Message::RemoveWinePrefix {
                    id: "adventure".into(),
                })
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!worker.is_finished());
        assert!(prefix.exists());

        drop(fence);
        let result = worker.join().unwrap().unwrap();
        assert!(matches!(result, Event::WinePrefixRemoved { id } if id == "adventure"));
        assert!(!prefix.exists());
    }
}
