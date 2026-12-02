//! Persisted game records and snapshot storage.

pub(crate) mod profile_use;
mod service;
mod store;

pub use gamemanager_config::{Preferences, ThemePreference};
pub use gamemanager_core::{Game, NewGame};
pub use service::Library;
