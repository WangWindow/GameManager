//! Read-only path fields cached for the lifetime of the desktop session.

use std::collections::HashMap;
use std::path::Path;

use gamemanager_ui_kit::backend::component::input::InputState;
use gamemanager_ui_kit::backend::{AppContext as _, Entity, Window};

pub(super) const DATA_ROOT: &str = "data-root";
pub(super) const LIBRARY_FILE: &str = "library-file";
pub(super) const PROFILES: &str = "profiles";
pub(super) const RUNTIMES: &str = "runtimes";
pub(super) const LOG_FILE: &str = "log-file";
pub(super) const WINE_DEFAULT: &str = "wine-default";
pub(super) const PYTHON_DIR: &str = "python-dir";
pub(super) const PYTHON_BIN: &str = "python-bin";

pub(super) fn wine_prefix(id: &str) -> String {
    format!("wine-prefix:{id}")
}

pub(super) fn component(key: &str) -> String {
    format!("component:{key}")
}

/// Caches input entities so a path field keeps focus, selection, and scroll
/// state across renders while its value follows the latest snapshot.
#[derive(Default)]
pub(super) struct PathCache {
    fields: HashMap<String, Entity<InputState>>,
}

impl PathCache {
    pub(super) fn sync(
        &mut self,
        key: impl Into<String>,
        value: &Path,
        window: &mut Window,
        cx: &mut gamemanager_ui_kit::backend::App,
    ) {
        let key = key.into();
        let value = value.to_string_lossy().into_owned();
        if let Some(state) = self.fields.get(&key) {
            if state.read(cx).value().as_ref() != value {
                state.update(cx, |state, cx| state.set_value(value, window, cx));
            }
        } else {
            let state = cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(value)
                    .placeholder("Not available")
            });
            self.fields.insert(key, state);
        }
    }

    pub(super) fn get(&self, key: &str) -> Option<Entity<InputState>> {
        self.fields.get(key).cloned()
    }
}
