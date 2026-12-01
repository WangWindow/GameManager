//! Project controls, composable widget parts, and design styles.
//!
//! Style determines widget shape and treatment; theme supplies semantic
//! colors. Project compositions expose their parts, and adapted native
//! controls retain their builders and state for per-instance overrides.
//!
//! ```rust
//! use gamemanager_ui_components::{AppButton, Configure as _};
//! use gamemanager_ui_kit::backend::px;
//!
//! let action = AppButton::new("apply")
//!     .label("Apply")
//!     .primary()
//!     .configure(|button| button.height(px(40.0)));
//! # drop(action);
//! ```

#![forbid(unsafe_code)]

pub mod button;
pub mod composition;
pub mod data;
pub mod feedback;
pub mod form_controls;
pub mod layout;
pub mod navigation;
pub mod overlays;
pub mod path;
pub mod selection;
pub mod style;
pub mod surface;
pub mod theme;

pub use button::{AppButton, ButtonTone};
pub use composition::{CodeBlock, Item, TextRole, aspect_ratio, scroll_area, text};
pub use data::{Avatar, Carousel, DataTable, Table, TraceLine, TraceStatus, trace};
pub use feedback::{Alert, Empty, Progress, ProgressState, Skeleton, Spinner, Toast, progress};
pub use form_controls::{
    Calendar, Combobox, DatePicker, Field, Form, InputGroup, Label, NativeSelect, OneTimeCode,
    StatefulSelect, TextArea, TextInput,
};
pub use layout::{PageHeader, SectionHeader, ToolbarGroup};
pub use navigation::{
    Accordion, AppMenuBar, Breadcrumb, Collapsible, ContextMenu, MenuBar, Pagination, PopupMenu,
    Sidebar, Tab, TabBar,
};
pub use overlays::{AlertDialog, Command, Dialog, HoverCard, Popover, Sheet, Tooltip};
pub use path::{PathField, RevealKind};
pub use selection::{Checkbox, RadioGroup, Slider, Switch, Toggle, ToggleGroup};
pub use style::Style;
pub use surface::{
    Card, Tone, badge, divider, empty_state, hint, icon_tile, info_callout, setting_row,
    settings_group,
};
pub use theme::{ColorExt, UiTheme, active, install, install_configuration};

pub use gamemanager_ui_kit::Configure;
pub use gamemanager_ui_theme as palettes;

/// Initializes native widget state and installs the initial style and theme.
///
/// Call once before opening a window. Change either choice afterwards with
/// [`install`] without initializing the widgets again.
pub fn init(cx: &mut gamemanager_ui_kit::backend::App, style: Style, theme: palettes::Theme) {
    gamemanager_ui_kit::backend::init(cx);
    install(cx, style, theme);
}

/// Shared click callback used by project controls.
type ClickHandler = std::rc::Rc<
    dyn Fn(
        &gamemanager_ui_kit::backend::ClickEvent,
        &mut gamemanager_ui_kit::backend::Window,
        &mut gamemanager_ui_kit::backend::App,
    ),
>;
