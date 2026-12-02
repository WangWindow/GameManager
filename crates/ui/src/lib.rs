//! Wayland desktop presentation built only on the application message API.

#![forbid(unsafe_code)]

mod components;
mod controls;
mod dialog;
mod editor;
mod forms;
mod launch;
mod library;
mod paths;
mod progress;
mod python;
mod scan;
mod settings;
mod shell;

pub use shell::run;

#[cfg(test)]
#[path = "../tests/unit/presentation.rs"]
mod presentation_tests;
