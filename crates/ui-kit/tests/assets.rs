//! Verifies that the registered asset source can serve every icon the shipped
//! interface actually draws.

#[cfg(not(target_family = "wasm"))]
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use gamemanager_ui_kit::assets::Assets;
use gpui_kit::AssetSource;
use gpui_kit::assets::{Assets as ComponentAssets, IconName};

/// Icons the previous `AppAssets` provider embedded next to the default source.
const OLD_EXTRA_ICONS: &[IconName] = &[
    IconName::FolderSearch,
    IconName::Gamepad2,
    IconName::Monitor,
    IconName::Trash,
];

fn assert_svg(path: &str, bytes: &[u8]) {
    let mut start = 0;
    if bytes.starts_with(b"\xEF\xBB\xBF") {
        start = 3;
    }
    while bytes
        .get(start)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        start += 1;
    }
    let body = &bytes[start..];
    let header = &body[..body.len().min(512)];
    let has_svg_root = body.starts_with(b"<svg")
        || (body.starts_with(b"<?xml")
            && header
                .windows(b"<svg".len())
                .any(|window| window == b"<svg"));

    assert!(
        has_svg_root,
        "`{path}` is not an SVG document (first bytes: {:?})",
        &body[..body.len().min(32)]
    );
    assert!(
        body.windows(b"</svg>".len())
            .any(|window| window == b"</svg>"),
        "`{path}` has no closing SVG tag"
    );
}

fn assert_icon_loads(assets: &Assets, name: &str, icon: IconName) {
    let path = icon.path();
    let bytes = assets
        .load(&path)
        .unwrap_or_else(|error| panic!("`{name}` ({path}) failed to load: {error}"))
        .unwrap_or_else(|| panic!("`{name}` ({path}) is missing from the asset source"));

    #[cfg(not(target_family = "wasm"))]
    assert!(
        matches!(&bytes, Cow::Borrowed(_)),
        "`{name}` ({path}) came from the debug filesystem instead of the embedded bundle; \
         enable rust-embed's `debug-embed` feature"
    );

    assert_svg(&path, &bytes);
}

fn catalog() -> BTreeMap<String, IconName> {
    IconName::ALL
        .iter()
        .copied()
        .map(|icon| (format!("{icon:?}"), icon))
        .collect()
}

fn crates_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("ui-kit lives inside the workspace crates directory")
        .to_path_buf()
}

fn collect_rust_sources(directory: &Path, sources: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", directory.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| {
                panic!("cannot read an entry in {}: {error}", directory.display())
            })
            .path();
        if path.is_dir() {
            collect_rust_sources(&path, sources);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            sources.push(path);
        }
    }
}

fn shipped_rust_sources() -> Vec<PathBuf> {
    let crates = crates_directory();
    let mut roots = Vec::new();
    let entries = fs::read_dir(&crates)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", crates.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot read an entry in {}: {error}", crates.display()))
            .path();
        let source = path.join("src");
        if source.is_dir() {
            roots.push(source);
        }
    }
    roots.sort();

    let mut sources = Vec::new();
    for root in roots {
        collect_rust_sources(&root, &mut sources);
    }
    sources.sort();
    sources
}

fn referenced_icon_names(source: &str) -> BTreeSet<String> {
    const MARKER: &str = "IconName::";

    let mut names = BTreeSet::new();
    let mut rest = source;
    while let Some(index) = rest.find(MARKER) {
        rest = &rest[index + MARKER.len()..];
        let end = rest
            .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
            .unwrap_or(rest.len());
        let name = &rest[..end];
        let is_variant = name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_uppercase());
        if is_variant && name != "ALL" {
            names.insert(name.to_owned());
        }
    }
    names
}

fn referenced_icons_in_shipped_crates() -> BTreeSet<String> {
    let sources = shipped_rust_sources();
    assert!(
        !sources.is_empty(),
        "no shipped Rust sources were found under {}",
        crates_directory().display()
    );

    let mut referenced = BTreeSet::new();
    for source_path in sources {
        let source = fs::read_to_string(&source_path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", source_path.display()));
        referenced.extend(referenced_icon_names(&source));
    }
    referenced
}

fn old_provider_serves(path: &str) -> bool {
    OLD_EXTRA_ICONS
        .iter()
        .any(|icon| icon.path().as_ref() == path)
        || ComponentAssets
            .load(path)
            .map(|bytes| bytes.is_some())
            .unwrap_or(false)
}

#[test]
fn complete_catalog_loads_as_svg() {
    let assets = Assets;

    assert!(
        IconName::ALL.len() > 1_000,
        "expected the complete shared catalog, found {} names",
        IconName::ALL.len()
    );

    for icon in IconName::ALL {
        assert_icon_loads(&assets, &format!("{icon:?}"), *icon);
    }
}

#[test]
fn icons_referenced_by_shipped_crates_load() {
    let referenced = referenced_icons_in_shipped_crates();
    assert!(
        !referenced.is_empty(),
        "source scanner found no `IconName::` references under {}",
        crates_directory().display()
    );

    let catalog = catalog();
    let assets = Assets;
    for name in referenced {
        let icon = catalog.get(&name).copied().unwrap_or_else(|| {
            panic!("`IconName::{name}` is used by shipped code but absent from IconName::ALL")
        });
        assert_icon_loads(&assets, &name, icon);
    }
}

#[test]
fn formerly_blank_icons_are_now_embedded() {
    // Fixed historical evidence: these 13 named icons were not served by the
    // previous default `Assets` plus the old ExtraIcons bundle. Keep this list
    // independent of the live source inventory so retiring or adding a control
    // never changes the regression.
    const FORMERLY_BLANK_ICONS: &[IconName] = &[
        IconName::AppWindow,
        IconName::ArrowUpDown,
        IconName::Columns3,
        IconName::Component,
        IconName::Download,
        IconName::LayoutGrid,
        IconName::List,
        IconName::ListFilter,
        IconName::Rows3,
        IconName::Terminal,
        IconName::Wine,
        IconName::Wrench,
        IconName::X,
    ];

    let assets = Assets;
    for icon in FORMERLY_BLANK_ICONS {
        let path = icon.path();
        assert!(
            !old_provider_serves(&path),
            "`{icon:?}` is no longer part of the fixed old-provider gap"
        );
        assert_icon_loads(&assets, &format!("{icon:?}"), *icon);
    }

    for icon in OLD_EXTRA_ICONS {
        assert_icon_loads(&assets, &format!("{icon:?}"), *icon);
    }
}

#[test]
fn built_in_control_icons_load() {
    const CONTROL_ICONS: &[IconName] = &[
        IconName::CircleAlert,
        IconName::CircleCheck,
        IconName::Copy,
        IconName::FolderOpen,
        IconName::FolderSearch,
        IconName::Info,
        IconName::TriangleAlert,
    ];

    let assets = Assets;
    for icon in CONTROL_ICONS {
        assert_icon_loads(&assets, &format!("{icon:?}"), *icon);
    }
}

#[test]
fn listing_includes_default_and_extended_icons() {
    let assets = Assets;
    let listed: BTreeSet<String> = assets
        .list("icons/")
        .expect("the asset source should list its icon directory")
        .into_iter()
        .map(|path| path.to_string())
        .collect();

    assert!(
        listed.len() >= IconName::ALL.len(),
        "listing returned {} paths for a {}-icon catalog",
        listed.len(),
        IconName::ALL.len()
    );
    for required in [
        "icons/folder-search.svg",
        "icons/gamepad-2.svg",
        "icons/search.svg",
        "icons/settings-2.svg",
    ] {
        assert!(
            listed.contains(required),
            "`{required}` is missing from the asset listing"
        );
    }
}
