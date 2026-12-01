//! Domain records and runner value objects shared by every GameManager layer.

#![forbid(unsafe_code)]

pub mod component;
pub mod game;
mod progress;
pub mod runner;

pub use component::Component;
pub use game::{Game, NewGame, validate_game_prefix, validate_text, validate_wine_prefix_id};
pub use progress::OperationProgress;
pub use runner::{
    LaunchTarget, NwjsEntry, RunnerKind, invalid, is_html, is_native, is_windows, package_manifest,
};
