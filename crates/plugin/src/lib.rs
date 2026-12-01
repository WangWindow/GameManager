//! Built-in runner plugins and the shared runtime components they require.

#![forbid(unsafe_code)]

mod archive;
mod args;
mod component;
mod download;
mod nwjs;
mod runner;
mod runtime_nwjs;
mod runtime_python;
mod runtime_umu;
mod umu;
mod wine;

pub use component::{
    install, install_with_progress, installed, remove, require, update, update_with_progress,
};
pub use runner::{Registry, Runner};
pub use runtime_python::{
    install as install_managed_python,
    install_with_progress as install_managed_python_with_progress, ready as managed_python_ready,
};
pub use wine::{
    prefix as wine_prefix, prefix_ready, prepare as prepare_wine, prepare_wine_prefix,
    ready as wine_ready, start_wine_tool, wine_list, wine_prefix_path,
};

#[cfg(test)]
#[path = "../tests/unit/archive.rs"]
mod archive_tests;

#[cfg(test)]
#[path = "../tests/unit/component.rs"]
mod component_tests;

#[cfg(test)]
#[path = "../tests/unit/download.rs"]
mod download_tests;
