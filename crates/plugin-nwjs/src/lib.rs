//! NW.js runner plugin: command preparation and runtime installation.

#![forbid(unsafe_code)]

mod component;
mod nwjs;
mod runtime;

pub use component::{install, installed, recover, remove, require};
pub use nwjs::prepare;
