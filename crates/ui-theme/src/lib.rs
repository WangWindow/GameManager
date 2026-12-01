//! Semantic color themes for the application.
//!
//! This crate resolves a [`Theme`] into a [`Palette`] of semantic color
//! tokens. It is dependency-free: widget styles, GPUI adapters, and
//! serialization live in their own crates.

#![forbid(unsafe_code)]

mod color;
mod palette;
mod theme;

pub use color::Color;
pub use palette::Palette;
pub use theme::{Appearance, Theme};
