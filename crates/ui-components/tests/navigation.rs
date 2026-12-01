//! Focused builder checks for the navigation and overlay control surface.
//!
//! Rendering and pointer interaction stay in the toolkit's own test suite;
//! these tests cover the project adapters, their required defaults, and that
//! every returned value still accepts native builders.

use gamemanager_ui_components::Configure as _;
use gamemanager_ui_components::navigation::{
    Accordion, AccordionItem, BreadcrumbItem, Collapsible, MenuBarItem, PaginationNav, Tab, TabBar,
    breadcrumb, menubar, navigation_menu, pagination, tabs,
};
use gamemanager_ui_components::overlays::{
    AlertDialog, Command, CommandEntry, CommandGroup, CommandItem, CommandState, DRAWER_PLACEMENT,
    Dialog, DialogButtonProps, DialogClose, DialogContent, DialogDescription, DialogFooter,
    DialogHeader, DialogTitle, HoverCard, HoverCardState, Placement, Popover, Sheet, SheetSettings,
    Tooltip,
};
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::Sizable as _;
use gamemanager_ui_kit::backend::component::button::Button;
use gamemanager_ui_kit::backend::component::menu::PopupMenuItem;
use gamemanager_ui_kit::backend::{ParentElement as _, Styled as _, px};

#[test]
fn navigation_menu_groups_real_popup_menus_and_keeps_native_builders() {
    let menu = navigation_menu("main-nav", "Primary")
        .menu("File", |menu, _, _| {
            menu.item(PopupMenuItem::new("Open"))
                .separator()
                .item(PopupMenuItem::new("Quit"))
        })
        .link("Docs", |_, _, _| {})
        .child(gamemanager_ui_kit::backend::div().child("Trailing slot"))
        .configure(|bar| bar.px(px(6.0)));

    assert_eq!(menu.len(), 2);
    assert!(!menu.is_empty());
}

#[test]
fn menubar_items_retain_icon_and_state_builders() {
    let menu = menubar("window-menu")
        .item(
            MenuBarItem::menu("View", |menu, _, _| menu)
                .icon(IconName::Info)
                .aria_label("View menu")
                .disabled(false)
                .selected(true),
        )
        .item(MenuBarItem::link("Home", |_, _, _| {}).selected(false));

    assert_eq!(menu.len(), 2);
}

#[test]
fn disclosures_and_tabs_keep_their_native_builders() {
    let accordion = Accordion::new("faq")
        .multiple(true)
        .bordered(false)
        .item(|_| {
            AccordionItem::new()
                .title("Question")
                .open(true)
                .child("Answer")
        });
    let collapsible = Collapsible::new()
        .open(true)
        .content("Body")
        .configure(|panel| panel.max_w(px(320.0)));
    let bar: TabBar = tabs("settings", 1)
        .child(Tab::new().label("General"))
        .child(Tab::new().label("Advanced"))
        .configure(|bar| bar.max_width(px(180.0)));

    let _ = (accordion, collapsible, bar);
}

#[test]
fn breadcrumb_and_pagination_add_navigation_landmarks() {
    let trail = breadcrumb("path", "Location")
        .item(BreadcrumbItem::new("Home"))
        .item(BreadcrumbItem::new("Games"))
        .child(gamemanager_ui_kit::backend::div().child("Trailing slot"))
        .configure(|nav| nav.px(px(4.0)));

    let pages: PaginationNav = pagination("pages", "Results", 3, 9)
        .visible_pages(5)
        .disabled(false)
        .small()
        .child(gamemanager_ui_kit::backend::div().child("1-20 of 180"))
        .configure(|nav| nav.px(px(4.0)));

    let _ = (trail, pages);
}

#[test]
fn overlay_builders_and_parts_stay_native() {
    let tooltip = Tooltip::new("Save").configure(|tip| tip.px(px(6.0)));
    let card = HoverCard::new("preview")
        .trigger(Button::new("preview-trigger").label("Preview"))
        .content(|_, _, _| gamemanager_ui_kit::backend::div().child("Details"));
    let popover = Popover::new("filters")
        .trigger(Button::new("filters-trigger").label("Filters"))
        .content(|_, _, _| gamemanager_ui_kit::backend::div().child("Body"));
    let group = CommandGroup::new()
        .label("Recent")
        .item(CommandItem::new().label("Open"));
    let entry = CommandEntry::from(group);
    let header = DialogHeader::new()
        .child(DialogTitle::new().child("Title"))
        .child(DialogDescription::new().child("Description"));
    let footer = DialogFooter::new().child(DialogClose::new());
    let content = DialogContent::new().child("Body");
    let props = DialogButtonProps::default()
        .ok_text("Save")
        .cancel_text("Cancel")
        .show_cancel(true);
    let settings = SheetSettings::default();

    assert_eq!(DRAWER_PLACEMENT, Placement::Bottom);
    let _ = (
        tooltip, card, popover, entry, header, footer, content, props, settings,
    );
}

#[test]
fn native_overlay_types_are_reexported() {
    fn accepts(
        _dialog: Option<Dialog>,
        _alert: Option<AlertDialog>,
        _sheet: Option<Sheet>,
        _command: Option<Command>,
        _state: Option<CommandState>,
        _hover_state: Option<HoverCardState>,
    ) {
    }

    accepts(None, None, None, None, None, None);
}
