//! Modal, anchored, and transient overlays.
//!
//! The native toolkit implementations are re-exported so callers keep the
//! builders, focus trapping, dismissal rules, and accessibility that belong to
//! each overlay. Project code adds only the missing compositions: a bottom
//! sheet named as a drawer, an alert dialog that defaults to confirm/cancel,
//! and the standard dialog parts grouped for callers.

use gamemanager_ui_kit::backend::{App, Window};

/// The edge overlays open from; the drawer uses [`Placement::Bottom`].
pub use gamemanager_ui_kit::backend::component::Placement;
/// Window entry points for opening dialogs, alert dialogs, sheets, and toasts.
pub use gamemanager_ui_kit::backend::component::WindowExt;
/// A searchable command palette and its state.
pub use gamemanager_ui_kit::backend::component::command::{
    Command, CommandEntry, CommandGroup, CommandItem, CommandState,
};
/// Modal dialog and alert dialog, their surface parts, and entrance styles.
pub use gamemanager_ui_kit::backend::component::dialog::{
    AlertDialog, Dialog, DialogButtonProps, DialogClose, DialogContent, DialogDescription,
    DialogEntrance, DialogFooter, DialogHeader, DialogTitle,
};
/// A delayed, hover-triggered rich preview.
pub use gamemanager_ui_kit::backend::component::hover_card::{HoverCard, HoverCardState};
/// Click- or focus-triggered anchored surfaces.
pub use gamemanager_ui_kit::backend::component::popover::{Popover, PopoverState};
/// The panel that slides in from a window edge.
pub use gamemanager_ui_kit::backend::component::sheet::{Sheet, SheetSettings};
/// Rich text accepted by [`Tooltip::new`].
pub use gamemanager_ui_kit::backend::component::text::Text;
/// Small contextual labels and their delay defaults.
pub use gamemanager_ui_kit::backend::component::tooltip::{Tooltip, TooltipDefaults};

/// A bottom sheet is the native drawer: it keeps the sheet's focus trap,
/// overlay dismissal, resizing, and slide motion while reading as a drawer.
pub const DRAWER_PLACEMENT: Placement = Placement::Bottom;

/// Opens a drawer: a native [`Sheet`] along the bottom edge.
///
/// The builder may run again when the sheet layer is rebuilt, so create any
/// stateful content before calling and capture the entity in the closure.
///
/// ```
/// # use gamemanager_ui_kit::backend::{App, ParentElement as _, Window};
/// # use gamemanager_ui_components::overlays::open_drawer;
/// # fn example(window: &mut Window, cx: &mut App) {
/// open_drawer(window, cx, |drawer, _, _| {
///     drawer.title("Details").child("Drawer body")
/// });
/// # }
/// ```
pub fn open_drawer<F>(window: &mut Window, cx: &mut App, build: F)
where
    F: Fn(Sheet, &mut Window, &mut App) -> Sheet + 'static,
{
    window.open_sheet_at(DRAWER_PLACEMENT, cx, build);
}

/// An alert dialog that starts with both the confirming and cancel actions.
///
/// The caller still chooses the activation and destructive variant through the
/// native [`AlertDialog`] builders; this only sets the shadcn default of an
/// action plus cancel.
#[must_use]
pub fn confirm_dialog(cx: &mut App) -> AlertDialog {
    AlertDialog::new(cx).confirm()
}
