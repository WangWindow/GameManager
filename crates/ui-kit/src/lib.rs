//! Shared GPUI adapters and embedded resources for project UI crates.

#![forbid(unsafe_code)]

pub mod assets;

pub use gpui_kit as backend;
pub use gpui_kit::assets::{IconName, IconNamed};

/// Applies a local override after a widget's default builder options.
pub trait Configure: Sized {
    fn configure(self, override_control: impl FnOnce(Self) -> Self) -> Self {
        override_control(self)
    }
}

impl<T> Configure for T {}
