#![forbid(unsafe_code)]

//! GameManager binary entry point: construct the application service once and
//! hand the same message API to either the CLI or the desktop UI.

#[cfg(not(target_os = "linux"))]
compile_error!("GameManager supports Linux only.");

mod cli;

use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser as _;

use gamemanager_app::Service;
use gamemanager_log::{Level, info};

fn main() -> ExitCode {
    // Let clap handle help, version, and parse errors before touching data.
    let command = cli::Cli::parse();
    let root = match cli::environment_data_directory() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("gamemanager: {error}");
            return ExitCode::FAILURE;
        }
    };
    let service = Service::new(root.clone());
    let level = Level::from_env()
        .or_else(|| service.log_level().ok())
        .unwrap_or_default();
    if let Err(error) = gamemanager_log::init(&root, level) {
        eprintln!("gamemanager: cannot initialize logging: {error}");
    }
    info!(
        "starting GameManager {} data={} arguments={}",
        env!("CARGO_PKG_VERSION"),
        root.display(),
        std::env::args_os().count().saturating_sub(1)
    );
    let code = cli::run(command, Arc::new(service));
    if code != ExitCode::SUCCESS {
        gamemanager_log::error!("command exited with failure");
    }
    code
}
