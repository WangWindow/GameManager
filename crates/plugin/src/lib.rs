//! Built-in runner plugins and the shared runtime components they require.

#![forbid(unsafe_code)]

mod args;
mod component;
mod runner;

pub use component::{
    install, install_with_progress, installed, remove, require, update, update_with_progress,
};
pub use gamemanager_plugin_python::{
    install as install_managed_python,
    install_with_progress as install_managed_python_with_progress, ready as managed_python_ready,
};
pub use gamemanager_plugin_umu::{
    finish_wine_prefix_removal, prefix_ready, prepare_wine, prepare_wine_prefix,
    remove_wine_prefix, stage_wine_prefix_removal, start_wine_tool, wine_list, wine_prefix,
    wine_prefix_path, wine_ready,
};
pub use gamemanager_plugin_utils::component_lock;
pub use runner::{ExitReport, LaunchOutcome, Registry, Runner};
