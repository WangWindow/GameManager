//! CPU-rendered desktop presentation built only on the application message API.
//!
//! The pass-1 interface uses CPUI's default light and dark themes and the
//! platform's native window decorations. It keeps no presentation components
//! of its own: widgets, theming, dialogs and toasts come from CPUI.

#![forbid(unsafe_code)]

mod app;
mod dialogs;
mod editor;
mod jobs;
mod launch;
mod library;
mod scan;
mod settings;

use std::io;
use std::sync::Arc;

use cpui::Options;

use app::GameManager;

/// Opens the desktop shell with one application context.
///
/// # Errors
///
/// Returns an error when the window or renderer cannot be created.
pub fn run(context: Arc<dyn gamemanager_api::Context>) -> io::Result<()> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the desktop requires an active Wayland session; use --help for command-line usage",
        ));
    }
    let options = Options::new("GameManager")
        .size(1180, 780)
        .min_size(720, 520)
        .app_id("io.choco.gamemanager");
    cpui::run(options, GameManager::new(context))
        .map_err(|error| io::Error::other(error.to_string()))
}
