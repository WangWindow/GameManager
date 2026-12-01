//! A text field for paths, with a reveal-in-folder action and optional browse.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::component::input::InputState;
use gamemanager_ui_kit::backend::{
    ClickEvent, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window, px,
};

use crate::button::AppButton;
use crate::form_controls::TextInput;

/// What the folder action is expected to reveal. Used only for the tooltip;
/// filesystem checks happen when the button is clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealKind {
    Directory,
    File,
}

#[derive(Clone)]
struct BrowseAction {
    icon: IconName,
    label: &'static str,
    handler: crate::ClickHandler,
}

/// A path presented as a real text field so it can be read and selected.
///
/// Read-only is the default because most paths are informational. Editable
/// fields opt in and add a browse action. The trailing folder button reveals a
/// directory, or opens the containing folder for a file. If the exact path does
/// not exist yet, the click resolves the nearest existing parent instead.
#[derive(Clone, IntoElement)]
pub struct PathField {
    state: Entity<InputState>,
    aria_label: SharedString,
    readonly: bool,
    disabled: bool,
    reveal: Option<(PathBuf, RevealKind)>,
    browse: Vec<BrowseAction>,
}

impl PathField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            aria_label: "Path".into(),
            readonly: true,
            disabled: false,
            reveal: None,
            browse: Vec::new(),
        }
    }

    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    /// Permit typing in the field.
    #[must_use]
    pub fn editable(mut self) -> Self {
        self.readonly = false;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Reveal a directory, or select a file in its containing folder.
    #[must_use]
    pub fn reveal(mut self, path: impl Into<PathBuf>) -> Self {
        self.reveal = Some((path.into(), RevealKind::Directory));
        self
    }

    /// Reveal the containing folder of a file.
    #[must_use]
    pub fn reveal_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.reveal = Some((path.into(), RevealKind::File));
        self
    }

    /// Add a generic picker action.
    #[must_use]
    pub fn on_browse(
        self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.browse_action(IconName::FolderSearch, "Browse…", handler)
    }

    /// Append a picker action with its own icon and accessible purpose.
    #[must_use]
    pub fn browse_action(
        mut self,
        icon: IconName,
        label: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.browse.push(BrowseAction {
            icon,
            label,
            handler: Rc::new(handler),
        });
        self
    }
}

/// Resolve a path to an existing directory without checking during render.
///
/// Directories open themselves. Files open their parent. A path that does not
/// exist yet walks to its nearest existing ancestor so the folder action still
/// does something useful for runtimes that have not been installed.
fn existing_folder(path: &Path) -> Option<PathBuf> {
    let start = match std::fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Some(path.to_path_buf()),
        Ok(_) => path.parent().map(Path::to_path_buf),
        Err(_) => Some(path.to_path_buf()),
    }?;
    for ancestor in start.ancestors() {
        if ancestor.is_dir() {
            return std::fs::canonicalize(ancestor)
                .ok()
                .or_else(|| Some(ancestor.to_path_buf()));
        }
    }
    std::env::current_dir()
        .ok()
        .filter(|path| path.is_dir())
        .or_else(|| Some(PathBuf::from("/")))
}

fn spawn_open(program: &str, arguments: &[&std::ffi::OsStr]) -> bool {
    match std::process::Command::new(program).args(arguments).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            true
        }
        Err(_) => false,
    }
}

/// Open a directory itself instead of revealing it inside its parent.
///
/// The XDG OpenDirectory portal opens the containing directory of the path it
/// receives, so passing the resolved folder to `reveal_path` would open one
/// level too high on Wayland. `xdg-open` accepts the directory as its target.
fn open_folder(path: PathBuf) {
    #[cfg(target_os = "linux")]
    {
        if !spawn_open("xdg-open", &[path.as_os_str()]) {
            let _ = spawn_open("gio", &[std::ffi::OsStr::new("open"), path.as_os_str()]);
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
    }
}

impl gpui::RenderOnce for PathField {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut input = TextInput::new(&self.state)
            .readonly(self.readonly)
            .disabled(self.disabled)
            .aria_label(self.aria_label.clone());

        if self.reveal.is_some() || !self.browse.is_empty() {
            let mut actions = gpui::div().h_flex().items_center().gap(px(2.0));
            for (index, browse) in self.browse.into_iter().enumerate() {
                actions = actions.child(
                    AppButton::new(gpui::ElementId::Name(
                        format!("path-browse-{}-{}", self.state.entity_id(), index).into(),
                    ))
                    .icon(browse.icon)
                    .small()
                    .disabled(self.disabled)
                    .tooltip(browse.label)
                    .aria_label(format!("{} ({})", browse.label, self.aria_label))
                    .on_click(move |event, window, cx| (browse.handler)(event, window, cx)),
                );
            }
            if let Some((path, kind)) = self.reveal {
                let (tooltip, aria_action) = match kind {
                    RevealKind::Directory => ("Open folder", "Open folder"),
                    RevealKind::File => ("Open containing folder", "Open containing folder"),
                };
                let label = self.aria_label.clone();
                let state = self.state.clone();
                actions = actions.child(
                    AppButton::new(("path-reveal", self.state.entity_id()))
                        .icon(IconName::FolderOpen)
                        .small()
                        .disabled(self.disabled)
                        .tooltip(tooltip)
                        .aria_label(format!("{aria_action} for {label}"))
                        .on_click(move |_, _, cx| {
                            let typed = state.read(cx).value().trim().to_owned();
                            let candidate = if typed.is_empty() {
                                path.clone()
                            } else {
                                PathBuf::from(typed)
                            };
                            if let Some(folder) = existing_folder(&candidate) {
                                open_folder(folder);
                            }
                        }),
                );
            }
            input = input.suffix(actions);
        }

        gpui::div()
            .flex_1()
            .min_w_0()
            .child(input)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_role_opens_the_directory_itself() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("games");
        std::fs::create_dir(&folder).unwrap();
        let resolved = existing_folder(&folder).unwrap();
        assert_eq!(resolved, std::fs::canonicalize(&folder).unwrap());
    }

    #[test]
    fn file_role_resolves_to_the_containing_folder() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("game.exe");
        std::fs::write(&file, b"stub").unwrap();
        let resolved = existing_folder(&file).unwrap();
        assert_eq!(resolved, std::fs::canonicalize(root.path()).unwrap());
    }

    #[test]
    fn missing_files_walk_to_the_nearest_existing_parent() {
        let root = tempfile::tempdir().unwrap();
        let missing = root
            .path()
            .join("runtimes/python/versions/missing/bin/python3");
        let resolved = existing_folder(&missing).unwrap();
        assert_eq!(resolved, std::fs::canonicalize(root.path()).unwrap());
    }

    #[test]
    fn missing_directories_also_walk_to_an_existing_parent() {
        let root = tempfile::tempdir().unwrap();
        let missing = root.path().join("not-created/yet");
        let resolved = existing_folder(&missing).unwrap();
        assert_eq!(resolved, std::fs::canonicalize(root.path()).unwrap());
    }
}
