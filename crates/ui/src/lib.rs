//! CPU-rendered desktop presentation built only on the application message API.
//!
//! The desktop uses CPUI's default light and dark themes and draws its own
//! title bar unless the preference selects the system decorations. Shared
//! layouts and control conventions compose CPUI widgets without replacing
//! its theming, dialogs or toasts.

#![forbid(unsafe_code)]

mod app;
mod chrome;
mod design;
mod dialogs;
mod editor;
mod jobs;
mod launch;
mod library;
mod locale;
mod scan;
mod settings;

use std::io;
use std::sync::Arc;

use cpui::Options;
use gamemanager_api::{Context, Event, Message, Snapshot};

use app::GameManager;

/// Opens the desktop shell with one application context.
///
/// # Errors
///
/// Returns an error when the window or renderer cannot be created.
pub fn run(context: Arc<dyn Context>) -> io::Result<()> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "the desktop requires an active Wayland session; use --help for command-line usage",
        ));
    }
    // Window decorations are fixed when the window is created, so read the
    // preference before opening it and reuse the same snapshot for the shell.
    let initial = match context.dispatch(Message::Snapshot) {
        Ok(Event::Snapshot(snapshot)) => Some(*snapshot),
        Ok(_) | Err(_) => None,
    };
    let custom_title_bar = initial
        .as_ref()
        .is_none_or(|snapshot: &Snapshot| snapshot.preferences.custom_title_bar);
    let language = initial
        .as_ref()
        .map_or_default(|snapshot: &Snapshot| snapshot.preferences.language);
    let locale = locale::install(language);
    let options = Options::new("GameManager")
        .size(1180, 780)
        .min_size(720, 520)
        .app_id("io.choco.gamemanager")
        .locale(locale)
        .decorations(!custom_title_bar);
    cpui::run(
        options,
        GameManager::with_initial(context, initial, custom_title_bar),
    )
    .map_err(|error| io::Error::other(error.to_string()))
}
