//! Runner registry: one trait, one implementation per launch method.

use std::io;
use std::process::Command;

use gamemanager_core::{Game, LaunchTarget, RunnerKind};
use gamemanager_log as logging;
use gamemanager_sandbox::{LaunchContext, LaunchOutcome, apply, route_output};

/// A launch method that can prepare its process and report its startup shape.
pub trait Runner: Send + Sync {
    fn kind(&self) -> RunnerKind;

    /// Builds the runner-owned prefix of the command line.
    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command>;

    /// Whether the process is direct or hands off to a wrapper.
    fn outcome(&self) -> LaunchOutcome;
}

/// The fixed built-in runner set. Third-party runners can be added by
/// implementing [`Runner`] and extending the registry.
#[derive(Clone, Copy, Debug, Default)]
pub struct Registry;

impl Registry {
    pub const fn new() -> Self {
        Self
    }

    fn runner(&self, kind: RunnerKind) -> &dyn Runner {
        match kind {
            RunnerKind::Native => &Native,
            RunnerKind::Nwjs => &Nwjs,
            RunnerKind::Umu => &Umu,
            RunnerKind::External => &External,
        }
    }

    /// Builds the complete command, including arguments, profile environment,
    /// working directory, and output routing.
    ///
    /// # Errors
    ///
    /// Returns runner validation, runtime availability, or profile errors.
    pub fn command(&self, game: &Game, context: &LaunchContext) -> io::Result<Command> {
        game.target.validate()?;
        let runner = self.runner(game.target.kind());
        let mut command = runner.prepare(game, context)?;
        command.args(
            game.arguments
                .iter()
                .map(|argument| crate::args::interpolate(argument, game)),
        );
        if matches!(game.target, LaunchTarget::External { .. })
            && !game
                .arguments
                .iter()
                .any(|arg| arg.contains("${game_path}"))
        {
            command.arg(game.target.path());
        }
        apply(&mut command, context)?;
        command.current_dir(&game.root);
        route_output(&mut command, context)?;
        Ok(command)
    }

    /// Starts a prepared game and reaps it without blocking the caller.
    ///
    /// # Errors
    ///
    /// Returns preparation errors or an actionable process-spawn error. A
    /// successful wrapper handoff does not imply that a runtime download or
    /// the game itself succeeded.
    pub fn launch(&self, game: &Game, context: &LaunchContext) -> io::Result<LaunchOutcome> {
        let mut command = self.command(game, context)?;
        let program = command.get_program().to_owned();
        logging::info!(
            "launching id={} runner={:?} program={:?}",
            game.id,
            game.target.kind(),
            program
        );
        logging::debug!(
            "command args={} cwd={} profile={}",
            command.get_args().count(),
            game.root.display(),
            context.profile.display()
        );
        let mut child = command.spawn().map_err(|error| {
            logging::error!("spawn failed for {program:?}: {error}");
            io::Error::new(
                error.kind(),
                format!("cannot start {program:?}: {error}; check the runner and entry settings"),
            )
        })?;
        logging::info!("spawned pid={}", child.id());
        let _ = std::thread::Builder::new()
            .name("game-reaper".into())
            .spawn(move || {
                let _ = child.wait();
            });
        Ok(self.runner(game.target.kind()).outcome())
    }
}

struct Native;

impl Runner for Native {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Native
    }

    fn prepare(&self, game: &Game, _: &LaunchContext) -> io::Result<Command> {
        Ok(Command::new(game.target.path()))
    }

    fn outcome(&self) -> LaunchOutcome {
        LaunchOutcome::Started
    }
}

struct External;

impl Runner for External {
    fn kind(&self) -> RunnerKind {
        RunnerKind::External
    }

    fn prepare(&self, game: &Game, _: &LaunchContext) -> io::Result<Command> {
        let LaunchTarget::External { program, .. } = &game.target else {
            return Err(gamemanager_core::invalid(
                "external runner received a non-external target",
            ));
        };
        Ok(Command::new(program))
    }

    fn outcome(&self) -> LaunchOutcome {
        LaunchOutcome::HandedOff
    }
}

struct Nwjs;

impl Runner for Nwjs {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Nwjs
    }

    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command> {
        let LaunchTarget::Nwjs { entry } = &game.target else {
            return Err(gamemanager_core::invalid(
                "NW.js runner received a non-NW.js target",
            ));
        };
        gamemanager_plugin_nwjs::prepare(game, entry, context)
    }

    fn outcome(&self) -> LaunchOutcome {
        LaunchOutcome::Started
    }
}

struct Umu;

impl Runner for Umu {
    fn kind(&self) -> RunnerKind {
        RunnerKind::Umu
    }

    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command> {
        gamemanager_plugin_umu::prepare(game, context)
    }

    fn outcome(&self) -> LaunchOutcome {
        LaunchOutcome::HandedOff
    }
}
