//! Command-line front end. It only speaks the application message API.

use std::env;
use std::error::Error;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Parser, Subcommand, ValueEnum};

use gamemanager_api::{
    Component, ComponentAction, Context, Event, GameDraft, LaunchError, LaunchOutcome,
    LaunchReport, Message, RunnerKind, ScanOptions, ScanRequest,
};

const APP_ID: &str = "io.choco.gamemanager";
const AFTER_HELP: &str = "\
Without a command, open the Wayland desktop application.
Scanning prints a preview only; import selected games in the desktop interface.
Arguments may contain ${game_path} and ${game_name}; quote them in your shell.
External commands receive the input last when no ${game_path} token is present.";

#[derive(Parser)]
#[command(
    name = "gamemanager",
    version,
    about = "Manage games, runtimes",
    after_help = AFTER_HELP,
    disable_help_subcommand = true
)]
pub(super) struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List imported games.
    List,
    /// Import an explicit executable, script, package, or HTML entry.
    Add {
        entry: PathBuf,
        /// Use a named Wine prefix for a Windows game.
        #[arg(long)]
        prefix: Option<String>,
    },
    /// Import an external command and its literal arguments.
    #[command(name = "add-external")]
    AddExternal {
        input: PathBuf,
        program: PathBuf,
        #[arg(last = true, allow_hyphen_values = true)]
        arguments: Vec<OsString>,
    },
    /// Start an imported game by ID.
    Launch {
        #[arg(value_parser = parse_game_id)]
        id: u64,
    },
    /// Remove game metadata by ID; profile files are preserved.
    Remove {
        #[arg(value_parser = parse_game_id)]
        id: u64,
    },
    /// Preview detected games below a directory.
    Scan { directory: PathBuf },
    /// Show shared component installation status.
    Components,
    /// Create or repair a Wine prefix (the original default if omitted).
    Wine { prefix: Option<String> },
    /// Install, update, or remove a shared component.
    Component {
        #[arg(value_enum)]
        action: ComponentActionArg,
        #[arg(value_enum)]
        name: ComponentName,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ComponentActionArg {
    Install,
    Update,
    Remove,
}

impl From<ComponentActionArg> for ComponentAction {
    fn from(action: ComponentActionArg) -> Self {
        match action {
            ComponentActionArg::Install => Self::Install,
            ComponentActionArg::Update => Self::Update,
            ComponentActionArg::Remove => Self::Remove,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ComponentName {
    Nwjs,
    Umu,
}

impl From<ComponentName> for Component {
    fn from(name: ComponentName) -> Self {
        match name {
            ComponentName::Nwjs => Component::Nwjs,
            ComponentName::Umu => Component::Umu,
        }
    }
}

/// Runs one command. Without a subcommand, opens the desktop UI.
pub(super) fn run(cli: Cli, context: Arc<dyn Context>) -> ExitCode {
    match execute(cli, &context) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            gamemanager_log::error!("{error}");
            eprintln!("gamemanager: {error}");
            if let Some(path) = error
                .downcast_ref::<LaunchError>()
                .and_then(|error| error.log.as_deref())
            {
                eprintln!("Launch log: {}", path.display());
            }
            ExitCode::FAILURE
        }
    }
}

fn execute(cli: Cli, context: &Arc<dyn Context>) -> Result<(), Box<dyn Error>> {
    match cli.command {
        None => gamemanager_ui::run(context.clone())?,
        Some(Command::List) => {
            let Event::Snapshot(snapshot) = context.dispatch(Message::Snapshot)? else {
                return Err(unexpected("snapshot").into());
            };
            for game in snapshot.games {
                println!("{}\t{}", game.id, game.title);
            }
        }
        Some(Command::Add { entry, prefix }) => {
            let draft = GameDraft {
                title: gamemanager_api::GameSummary::title_for(&entry),
                root: None,
                entry,
                runner: RunnerKind::Native,
                explicit_runner: false,
                command: None,
                arguments: Vec::new(),
                cover: None,
                wine_prefix: prefix,
            };
            print_added(context.dispatch(Message::AddGame(draft))?)?;
        }
        Some(Command::AddExternal {
            input,
            program,
            arguments,
        }) => {
            let arguments = arguments
                .iter()
                .map(|arg| {
                    arg.to_str()
                        .map(str::to_owned)
                        .ok_or_else(|| unexpected("configured arguments must be UTF-8"))
                })
                .collect::<io::Result<Vec<_>>>()?;
            let draft = GameDraft {
                title: gamemanager_api::GameSummary::title_for(&input),
                root: None,
                entry: input,
                runner: RunnerKind::External,
                explicit_runner: true,
                command: Some(program),
                arguments,
                cover: None,
                wine_prefix: None,
            };
            print_added(context.dispatch(Message::AddGame(draft))?)?;
        }
        Some(Command::Launch { id }) => {
            let LaunchReport { title, outcome, .. } = context.launch(id, None)?;
            match outcome {
                LaunchOutcome::Started => println!("Process started for {title}"),
                LaunchOutcome::HandedOff => {
                    println!("Launcher started for {title}; game startup not confirmed");
                }
                LaunchOutcome::Exited { status } => {
                    println!("Process for {title} exited during startup ({status})");
                }
                LaunchOutcome::Unconfirmed => {
                    println!("Could not confirm process startup for {title}");
                }
            }
        }
        Some(Command::Remove { id }) => {
            context.dispatch(Message::RemoveGame { id })?;
        }
        Some(Command::Scan { directory }) => {
            let Event::Scanned(candidates) = context.dispatch(Message::Scan(ScanRequest {
                directory,
                options: ScanOptions::default(),
            }))?
            else {
                return Err(unexpected("scan").into());
            };
            for candidate in candidates {
                for entry in candidate.entries {
                    println!(
                        "{}\t{}\t{}",
                        candidate.title,
                        entry.runner.label(),
                        entry.path.display()
                    );
                }
            }
        }
        Some(Command::Wine { prefix }) => {
            let message = match prefix {
                Some(id) => Message::PrepareWinePrefix { id },
                None => Message::PrepareWine,
            };
            let directory = match context.dispatch(message)? {
                Event::WinePrefixPrepared(prefix) => prefix.directory,
                Event::WinePrepared(wine) => wine.directory,
                _ => return Err(unexpected("Wine preparation").into()),
            };
            println!("{}", directory.display());
        }
        Some(Command::Components) => {
            let Event::Snapshot(snapshot) = context.dispatch(Message::Snapshot)? else {
                return Err(unexpected("snapshot").into());
            };
            for component in snapshot.components {
                println!(
                    "{}\t{}",
                    component.component.key(),
                    component.version.as_deref().unwrap_or("not installed")
                );
            }
        }
        Some(Command::Component { action, name }) => {
            context.dispatch(Message::Component {
                component: name.into(),
                action: action.into(),
            })?;
        }
    }
    Ok(())
}

fn print_added(event: Event) -> Result<(), Box<dyn Error>> {
    match event {
        Event::GameSaved { id } => {
            println!("{id}");
            Ok(())
        }
        _ => Err(unexpected("game save").into()),
    }
}

fn unexpected(expected: &str) -> io::Error {
    io::Error::other(format!(
        "unexpected application response; expected {expected}"
    ))
}

fn parse_game_id(value: &str) -> Result<u64, String> {
    value
        .parse::<u64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or_else(|| String::from("game ID must be a positive integer"))
}

/// Resolves the application-data directory without creating it.
pub fn data_directory(xdg: Option<&OsStr>, home: Option<&OsStr>) -> io::Result<PathBuf> {
    xdg.map(Path::new)
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
        .or_else(|| {
            home.map(Path::new)
                .filter(|path| path.is_absolute())
                .map(|path| path.join(".local/share"))
        })
        .map(|path| path.join(APP_ID))
        .ok_or_else(|| unexpected("set an absolute XDG_DATA_HOME or HOME"))
}

/// Reads the standard environment and returns the data directory.
pub fn environment_data_directory() -> io::Result<PathBuf> {
    data_directory(
        env::var_os("XDG_DATA_HOME").as_deref(),
        env::var_os("HOME").as_deref(),
    )
}
