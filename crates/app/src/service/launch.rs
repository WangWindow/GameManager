//! Resolves the stored game and translates runner observations into the app API.

use std::io;

use gamemanager_api::{
    ApiError, LaunchError, LaunchExit, LaunchExitCallback, LaunchOutcome, LaunchReport,
};
use gamemanager_core::{Game, LaunchTarget, NwjsEntry, RunnerKind};
use gamemanager_log as logging;
use gamemanager_plugin as plugin;
use gamemanager_sandbox::LaunchContext;

use crate::library::profile_use::ProfileUse;

use super::Service;

impl Service {
    pub(super) fn launch_game(
        &self,
        id: u64,
        on_exit: Option<LaunchExitCallback>,
    ) -> Result<LaunchReport, LaunchError> {
        let profile_use = ProfileUse::lock(self.root()).map_err(ApiError::from)?;
        let (game, preferences) = self
            .library
            .game_and_preferences(id)
            .map_err(ApiError::from)?;
        let context = LaunchContext::new(
            self.root().to_path_buf(),
            self.library.profile(&game.profile_id),
            preferences.record_logs,
        );
        let outcome = self
            .launch_process(&game, &context, profile_use, on_exit)
            .map_err(|error| launch_error(&game, &context, error))?;
        logging::debug!("launch returned {outcome:?}");
        Ok(LaunchReport {
            title: game.title,
            log: available_log(&context),
            outcome: match outcome {
                plugin::LaunchOutcome::Started => LaunchOutcome::Started,
                plugin::LaunchOutcome::HandedOff => LaunchOutcome::HandedOff,
                plugin::LaunchOutcome::Exited { status } => LaunchOutcome::Exited { status },
                plugin::LaunchOutcome::Unconfirmed => LaunchOutcome::Unconfirmed,
            },
        })
    }

    fn launch_process(
        &self,
        game: &Game,
        context: &LaunchContext,
        profile_use: ProfileUse,
        on_exit: Option<LaunchExitCallback>,
    ) -> io::Result<plugin::LaunchOutcome> {
        self.library.check_profile_for_launch(game)?;
        let mut context = context.clone();
        if game.target.kind() == RunnerKind::Umu {
            let prefix = plugin::wine_prefix_path(self.root(), game.wine_prefix.as_deref())?;
            context = context.with_wine_prefix(prefix);
        }
        logging::info!(
            "launch id={} title={:?} runner={:?} profile={}",
            game.id,
            game.title,
            game.target.kind(),
            context.profile.display()
        );
        self.runners.launch_with_spawn(
            game,
            &context,
            |command| profile_use.spawn(&context.profile, command),
            Box::new(move |exit| {
                if let Some(on_exit) = on_exit {
                    on_exit(
                        exit.map(|exit| LaunchExit {
                            success: exit.success,
                            status: exit.status,
                        })
                        .map_err(ApiError::from),
                    );
                }
            }),
        )
    }
}

fn launch_error(game: &Game, context: &LaunchContext, error: io::Error) -> LaunchError {
    let target = game.target.path();
    let missing_entry = if matches!(target.try_exists(), Ok(false)) {
        Some(target.to_path_buf())
    } else if let LaunchTarget::Nwjs {
        entry: NwjsEntry::Package { root },
    } = &game.target
    {
        let manifest = root.join("package.json");
        matches!(manifest.try_exists(), Ok(false)).then_some(manifest)
    } else {
        None
    };
    LaunchError {
        message: missing_entry.as_ref().map_or_else(
            || error.to_string(),
            |entry| format!("Game entry not found: {}", entry.display()),
        ),
        missing_entry,
        log: available_log(context),
    }
}

fn available_log(context: &LaunchContext) -> Option<std::path::PathBuf> {
    if !context.record_logs {
        return None;
    }
    let log = context.log();
    log.is_file().then_some(log)
}
