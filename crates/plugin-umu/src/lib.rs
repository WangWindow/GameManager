//! UMU runner plugin: launcher, Wine prefixes, and runtime installation.

#![forbid(unsafe_code)]

mod component;
mod runtime;
mod umu;
mod wine;

pub use component::{install, installed, remove, require};
pub use umu::prepare;
pub use wine::{
    finish_wine_prefix_removal, prefix as wine_prefix, prefix_ready, prepare as prepare_wine,
    prepare_wine_prefix, ready as wine_ready, remove_wine_prefix, stage_wine_prefix_removal,
    start_wine_tool, wine_list, wine_prefix_path,
};
