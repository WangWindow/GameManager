//! Runner registry: one trait, one implementation per launch method.

use std::io;
use std::process::{Child, Command, ExitStatus};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gamemanager_core::{Game, LaunchTarget, RunnerKind};
use gamemanager_log as logging;
use gamemanager_sandbox::{LaunchContext, apply, record, route_output};

/// How long a fresh process is watched before its startup outcome is reported.
const STARTUP_GRACE: Duration = Duration::from_millis(1000);
/// Poll interval used while observing a fresh process.
const STARTUP_POLL: Duration = Duration::from_millis(25);

/// Initial observation of the spawned process.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LaunchOutcome {
    /// The directly started process survived the startup grace period.
    Started,
    /// A wrapper survived the grace period, not necessarily the game.
    HandedOff,
    /// The process exited cleanly during startup.
    Exited { status: String },
    /// The process was spawned but could not be observed.
    Unconfirmed,
}

/// A launch method that can prepare its process.
pub trait Runner: Send + Sync {
    /// Builds the runner-owned prefix of the command line.
    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command>;

    /// Whether the prepared command is a wrapper rather than the game itself.
    fn hands_off(&self) -> bool;
}

/// The fixed, compile-time set of built-in runners.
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

    /// Starts a prepared game and briefly observes startup before returning.
    ///
    /// A process that exits unsuccessfully during the startup grace period is
    /// reported as an error with its exit code or signal. A clean immediate
    /// exit is reported as [`LaunchOutcome::Exited`]. A process still running
    /// after the grace period is reported as [`LaunchOutcome::Started`] for a
    /// direct game process or [`LaunchOutcome::HandedOff`] for a wrapper, then
    /// reaped in the background. A failed observation is reported as
    /// [`LaunchOutcome::Unconfirmed`] and the process is still reaped. While the
    /// manager process stays alive, later failures are logged to the profile
    /// but cannot be surfaced as a launch error. A short-lived CLI cannot
    /// record an exit that happens after it has already returned.
    ///
    /// # Errors
    ///
    /// Returns preparation errors, an actionable process-spawn error, or a
    /// startup failure. A surviving wrapper handoff does not imply that a
    /// runtime download or the game itself succeeded.
    pub fn launch(&self, game: &Game, context: &LaunchContext) -> io::Result<LaunchOutcome> {
        self.launch_with_exit(game, context, Box::new(|_| {}))
    }

    /// Starts a prepared game like [`launch`] and reports the process's final
    /// status through `on_exit`.
    ///
    /// The callback runs at most once, after the corresponding log entry: for a
    /// clean exit within the startup grace, or for a completed background wait
    /// (success, nonzero exit, wait error), including after an observation
    /// failure. A nonzero startup exit is returned as an error without invoking
    /// the callback. A surviving wrapper is not the game, so
    /// [`LaunchOutcome::HandedOff`] still does not confirm game startup.
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`launch`].
    pub fn launch_with_exit(
        &self,
        game: &Game,
        context: &LaunchContext,
        on_exit: ExitCallback,
    ) -> io::Result<LaunchOutcome> {
        self.launch_with_spawn(game, context, |command| command.spawn(), on_exit)
    }

    /// Launches a game using the caller's spawn transaction.
    ///
    /// The transaction may coordinate the spawn with application state. On
    /// success it hands the child back so the runner can observe and reap it.
    /// On error it must not leave an untracked child running.
    ///
    /// # Errors
    ///
    /// Returns preparation, spawn transaction, or startup errors.
    pub fn launch_with_spawn(
        &self,
        game: &Game,
        context: &LaunchContext,
        spawn: impl FnOnce(&mut Command) -> io::Result<Child>,
        on_exit: ExitCallback,
    ) -> io::Result<LaunchOutcome> {
        let completion = Arc::new(Completion::new(on_exit));
        let kind = game.target.kind();
        let mut command = self.command(game, context).map_err(|error| {
            let line = format!(
                "prepare failed id={} runner={} entry={:?} error={error}",
                game.id,
                kind.label(),
                game.target.path(),
            );
            logging::error!("{line}");
            record_best_effort(context, &line);
            error
        })?;
        let program = command.get_program().to_owned();
        logging::info!(
            "launching id={} runner={:?} program={:?}",
            game.id,
            kind,
            program
        );
        logging::debug!(
            "command args={} cwd={} profile={}",
            command.get_args().count(),
            game.root.display(),
            context.profile.display()
        );
        // Written before spawn so the attempt is visible even if the child
        // writes to the same log immediately or fails to start.
        record_best_effort(
            context,
            &format!(
                "launch prepared id={} runner={} program={:?}",
                game.id,
                kind.label(),
                program
            ),
        );
        let started = Instant::now();
        let mut child = spawn(&mut command).map_err(|error| {
            let line = format!(
                "spawn failed id={} runner={} program={:?} error={error}",
                game.id,
                kind.label(),
                program
            );
            logging::error!("{line}");
            record_best_effort(context, &line);
            io::Error::new(
                error.kind(),
                format!("cannot start {program:?}: {error}; check the runner and entry settings"),
            )
        })?;
        let pid = child.id();
        let label = format!(
            "pid={pid} program={:?} id={} runner={}",
            program,
            game.id,
            kind.label()
        );
        logging::info!("spawned pid={pid}");
        record_best_effort(context, &format!("launch start {label}"));

        let runner = self.runner(kind);
        let outcome = match observe(&mut child) {
            Ok(Some(exit)) => {
                let elapsed = started.elapsed().as_secs_f32();
                let status = status_text(exit);
                if exit.success() {
                    let line = format!(
                        "process exited cleanly {label} status={status} elapsed={elapsed:.1}s"
                    );
                    logging::info!("{line}");
                    record_best_effort(context, &line);
                    completion.finish(Ok(ExitReport {
                        success: true,
                        status: status.clone(),
                    }));
                    return Ok(LaunchOutcome::Exited { status });
                }
                let line = format!("startup failed {label} status={status} elapsed={elapsed:.1}s");
                logging::error!("{line}");
                record_best_effort(context, &line);
                return Err(io::Error::other(format!(
                    "{program:?} exited during startup ({status})"
                )));
            }
            Ok(None) => {
                let outcome = if runner.hands_off() {
                    LaunchOutcome::HandedOff
                } else {
                    LaunchOutcome::Started
                };
                logging::info!(
                    "{label} still running after {:.1}s; reporting {outcome:?}",
                    STARTUP_GRACE.as_secs_f32()
                );
                record_best_effort(
                    context,
                    &format!(
                        "startup observation complete {label} after {:.1}s; still running outcome={outcome:?}; startup is not confirmed",
                        STARTUP_GRACE.as_secs_f32()
                    ),
                );
                outcome
            }
            Err(error) => {
                logging::warn!("cannot observe {label}: {error}");
                record_best_effort(
                    context,
                    &format!(
                        "startup observation failed {label} error={error}; process state is unconfirmed"
                    ),
                );
                LaunchOutcome::Unconfirmed
            }
        };

        // One reap path for a surviving child and for a failed observation.
        reap(child, context.clone(), label, started, completion);
        Ok(outcome)
    }
}

/// Final status of a process observed after a launch returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitReport {
    pub success: bool,
    pub status: String,
}

type ExitCallback = Box<dyn FnOnce(io::Result<ExitReport>) + Send>;

/// Guarantees a launch-completion callback runs at most once.
struct Completion(Mutex<Option<ExitCallback>>);

impl Completion {
    fn new(on_exit: ExitCallback) -> Self {
        Self(Mutex::new(Some(on_exit)))
    }

    fn finish(&self, result: io::Result<ExitReport>) {
        let callback = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(callback) = callback {
            callback(result);
        }
    }
}

/// Watches a fresh process for at most [`STARTUP_GRACE`].
fn observe(child: &mut Child) -> io::Result<Option<ExitStatus>> {
    let deadline = Instant::now() + STARTUP_GRACE;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Ok(None);
        }
        std::thread::sleep(STARTUP_POLL.min(remaining));
    }
}

/// Describes an exit status for diagnostics and user-facing errors.
fn status_text(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        return format!("exit code {code}");
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if let Some(signal) = status.signal() {
            return format!("signal {signal}");
        }
    }
    "an unknown status".to_string()
}

/// Appends a diagnostic line, logging but otherwise ignoring log failures.
fn record_best_effort(context: &LaunchContext, line: &str) {
    if let Err(error) = record(context, line) {
        logging::warn!(
            "cannot append to launch log {}: {error}",
            context.log().display()
        );
    }
}

/// Reaps a surviving process off the calling thread and records its exit.
fn reap(
    mut child: Child,
    context: LaunchContext,
    label: String,
    started: Instant,
    completion: Arc<Completion>,
) {
    let thread_completion = Arc::clone(&completion);
    let spawned = std::thread::Builder::new()
        .name("game-reaper".into())
        .spawn(move || match child.wait() {
            Ok(exit) => {
                let elapsed = started.elapsed().as_secs_f32();
                let success = exit.success();
                let status = status_text(exit);
                if success {
                    logging::info!("{label} exited cleanly status={status} elapsed={elapsed:.1}s");
                } else {
                    logging::warn!(
                        "{label} exited unsuccessfully status={status} elapsed={elapsed:.1}s"
                    );
                }
                record_best_effort(
                    &context,
                    &format!("process exited {label} status={status} elapsed={elapsed:.1}s"),
                );
                thread_completion.finish(Ok(ExitReport { success, status }));
            }
            Err(error) => {
                logging::warn!("cannot wait for {label}: {error}");
                record_best_effort(
                    &context,
                    &format!("process wait failed {label} error={error}"),
                );
                thread_completion.finish(Err(error));
            }
        });
    if let Err(error) = spawned {
        logging::warn!("cannot start process reaper: {error}");
        completion.finish(Err(error));
    }
}

struct Native;

impl Runner for Native {
    fn prepare(&self, game: &Game, _: &LaunchContext) -> io::Result<Command> {
        Ok(Command::new(game.target.path()))
    }

    fn hands_off(&self) -> bool {
        false
    }
}

struct External;

impl Runner for External {
    fn prepare(&self, game: &Game, _: &LaunchContext) -> io::Result<Command> {
        let LaunchTarget::External { program, .. } = &game.target else {
            return Err(gamemanager_core::invalid(
                "external runner received a non-external target",
            ));
        };
        Ok(Command::new(program))
    }

    fn hands_off(&self) -> bool {
        true
    }
}

struct Nwjs;

impl Runner for Nwjs {
    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command> {
        let LaunchTarget::Nwjs { entry } = &game.target else {
            return Err(gamemanager_core::invalid(
                "NW.js runner received a non-NW.js target",
            ));
        };
        gamemanager_plugin_nwjs::prepare(game, entry, context)
    }

    fn hands_off(&self) -> bool {
        false
    }
}

struct Umu;

impl Runner for Umu {
    fn prepare(&self, game: &Game, context: &LaunchContext) -> io::Result<Command> {
        gamemanager_plugin_umu::prepare(game, context)
    }

    fn hands_off(&self) -> bool {
        true
    }
}
