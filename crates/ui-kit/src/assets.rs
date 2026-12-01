//! Embedded resources registered by the desktop application.
//!
//! [`gpui_kit::assets::IconName`] exposes the complete bundled Lucide catalog,
//! but [`gpui_kit::assets::Assets`] intentionally embeds only the original
//! default component icons. Any other named icon therefore resolves to a path
//! that the default source cannot load, which GPUI renders as an empty slot.
//!
//! This provider serves [`gpui_kit::assets::AllAssets`] instead. That source
//! embeds every bundled SVG on native targets (and uses the complete catalog
//! loader on WASM), so custom Lucide names such as `Gamepad2`, `FolderSearch`,
//! `Settings2`, and `LayoutGrid` resolve alongside the component defaults.

use std::borrow::Cow;

use gpui_kit::assets::{AllAssets, Assets as ComponentAssets};
use gpui_kit::{AssetSource, Result, SharedString};

/// Complete embedded asset provider for the application window.
///
/// Register it with
/// `gpui_kit::application().with_assets(gamemanager_ui_kit::assets::Assets)`.
/// The default component bundle remains a fallback for any path that the
/// complete catalog does not include.
#[derive(Clone, Copy, Debug, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match AllAssets.load(path) {
            Ok(Some(bytes)) => Ok(Some(bytes)),
            Ok(None) | Err(_) => ComponentAssets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = AllAssets.list(path)?;
        paths.extend(ComponentAssets.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
