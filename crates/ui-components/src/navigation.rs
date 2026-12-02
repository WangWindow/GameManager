//! Navigation, disclosure, and menu controls.
//!
//! The toolkit types are re-exported unchanged so callers keep their builders,
//! state, keyboard handling, and accessibility. The project adds only the
//! pieces the toolkit leaves to the application: landmark semantics for
//! breadcrumbs and pagination, a per-view menu strip that opens real
//! [`PopupMenu`]s, and the shadcn-style naming for the native application menu
//! bar.
//!
//! A per-view [`MenuBar`] is a group of ordinary tab stops, not an ARIA
//! menubar with arrow-key roving between top-level entries. Once a popup
//! opens, the toolkit owns its keyboard navigation. Use [`AppMenuBar`] when
//! the window-wide menubar pattern is required.
//!
//! ```
//! use gamemanager_ui_components::navigation::{navigation_menu, PopupMenuItem};
//!
//! let menu = navigation_menu("main-nav", "Main")
//!     .menu("File", |menu, _, _| {
//!         menu.item(PopupMenuItem::new("Open"))
//!             .separator()
//!             .item(PopupMenuItem::new("Quit"))
//!     })
//!     .link("Docs", |_, _, _| {});
//! # drop(menu);
//! ```

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::base::LogicalStyledExt as _;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::component::button::{Button, ButtonVariants as _};
use gamemanager_ui_kit::backend::component::{
    Disableable as _, Icon, Selectable as _, Sizable, Size,
};
use gamemanager_ui_kit::backend::{
    AnyElement, App, ClickEvent, Context, ElementId, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, px,
};

use crate::button::apply_selected_style;
use crate::theme::UiTheme;

/// Vertically stacked disclosure items that expand to reveal content.
pub use gamemanager_ui_kit::backend::component::accordion::{Accordion, AccordionItem};
/// A trail of links ending at the current location.
pub use gamemanager_ui_kit::backend::component::breadcrumb::{Breadcrumb, BreadcrumbItem};
/// A trigger/content pair that expands in place without accordion grouping.
pub use gamemanager_ui_kit::backend::component::collapsible::Collapsible;
/// The tab list and its individual tabs.
pub use gamemanager_ui_kit::backend::component::tab::{Tab, TabBar, TabVariant};

/// The edge a [`Sidebar`] sits against.
pub use gamemanager_ui_kit::backend::component::Side;
/// The application menu bar for the window's native menus.
///
/// It renders the menus registered through
/// [`GlobalState::set_app_menus`](gamemanager_ui_kit::backend::component::GlobalState), so it is
/// the right choice for a window-wide File/Edit/View bar. For menus that belong
/// to one view, use [`MenuBar`] instead.
pub use gamemanager_ui_kit::backend::component::menu::AppMenuBar;
/// Turns any selectable interactive element into a dropdown trigger.
pub use gamemanager_ui_kit::backend::component::menu::DropdownMenu;
/// Attaches a menu to any interactive element that is shown on right click.
pub use gamemanager_ui_kit::backend::component::menu::{
    ContextMenu, ContextMenuExt, ContextMenuState,
};
/// The native popup menu and its items.
pub use gamemanager_ui_kit::backend::component::menu::{PopupMenu, PopupMenuItem};
/// Page navigation through a collection.
pub use gamemanager_ui_kit::backend::component::pagination::Pagination;
/// The toolkit sidebar and its parts. The application owns the actual sidebar
/// composition, so the kit exposes the pieces rather than installing one.
pub use gamemanager_ui_kit::backend::component::sidebar::{
    Sidebar, SidebarCollapsible, SidebarFooter, SidebarGroup, SidebarHeader, SidebarItem,
    SidebarMenu, SidebarMenuItem, SidebarToggleButton,
};

/// The callback a menu bar item runs when it opens its popup.
type MenuBuilder = dyn Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static;
type MenuAction = dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static;

/// One trigger in a [`MenuBar`]: either a real popup menu or a plain link.
#[derive(Clone)]
pub struct MenuBarItem {
    label: SharedString,
    aria_label: Option<SharedString>,
    icon: Option<IconName>,
    disabled: bool,
    selected: bool,
    kind: MenuBarItemKind,
}

#[derive(Clone)]
enum MenuBarItemKind {
    Menu(Rc<MenuBuilder>),
    Link(Rc<MenuAction>),
}

impl MenuBarItem {
    /// A trigger that opens the menu built by `build`.
    pub fn menu(
        label: impl Into<SharedString>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            aria_label: None,
            icon: None,
            disabled: false,
            selected: false,
            kind: MenuBarItemKind::Menu(Rc::new(build)),
        }
    }

    /// A navigation link rather than a menu.
    pub fn link(
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            aria_label: None,
            icon: None,
            disabled: false,
            selected: false,
            kind: MenuBarItemKind::Link(Rc::new(on_click)),
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Overrides the accessible name without changing the visible label.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Marks the destination as the current page.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn render(&self, bar_id: &SharedString, index: usize, theme: &UiTheme) -> AnyElement {
        let id = ElementId::Name(format!("{}-item-{index}", bar_id.as_ref()).into());
        let mut button = Button::new(id)
            .ghost()
            .label(self.label.clone())
            .disabled(self.disabled)
            .selected(self.selected);
        if self.selected && !self.disabled {
            button = apply_selected_style(button, theme);
        }
        if let Some(icon) = self.icon {
            button = button.icon(Icon::new(icon));
        }
        if let Some(label) = self.aria_label.clone() {
            button = button.accessibility_label(label);
        }
        match &self.kind {
            MenuBarItemKind::Menu(build) => {
                let build = build.clone();
                button
                    .dropdown_menu(move |menu, window, cx| build(menu, window, cx))
                    .into_any_element()
            }
            MenuBarItemKind::Link(on_click) => {
                let on_click = on_click.clone();
                button
                    .on_click(move |event, window, cx| on_click(event, window, cx))
                    .into_any_element()
            }
        }
    }
}

/// A horizontal strip of menu triggers for one view.
///
/// Each menu entry opens a real [`PopupMenu`] through [`DropdownMenu`], so the
/// open menu keeps its submenus, check marks, shortcut hints, dismissal, and
/// focus handling. The top-level triggers are ordinary tab stops grouped under
/// [`Role::Group`]; use [`AppMenuBar`] when the platform menubar's roving
/// arrow-key model is required. Use [`navigation_menu`] for a navigation
/// landmark and [`MenuBar::link`] for plain destinations.
#[derive(IntoElement)]
pub struct MenuBar {
    id: SharedString,
    role: Role,
    aria_label: Option<SharedString>,
    style: StyleRefinement,
    items: Vec<MenuBarItem>,
    children: Vec<AnyElement>,
}

impl MenuBar {
    /// Creates an empty menu strip. Its accessible role is [`Role::Group`].
    #[must_use]
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            role: Role::Group,
            aria_label: None,
            style: StyleRefinement::default(),
            items: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Sets the accessible name of the bar.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn item(mut self, item: MenuBarItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds a trigger that opens a real popup menu.
    #[must_use]
    pub fn menu(
        self,
        label: impl Into<SharedString>,
        build: impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
    ) -> Self {
        self.item(MenuBarItem::menu(label, build))
    }

    /// Adds a plain navigation link.
    #[must_use]
    pub fn link(
        self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.item(MenuBarItem::link(label, on_click))
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl ParentElement for MenuBar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for MenuBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for MenuBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            role,
            aria_label,
            style,
            items,
            children,
        } = self;
        let mut bar = gpui::div()
            .id(id.clone())
            .role(role)
            .h_flex()
            .flex_row_dir(cx)
            .items_center()
            .gap(px(2.0))
            .refine_style(&style);
        if let Some(label) = aria_label {
            bar = bar.aria_label(label);
        }
        let theme = crate::theme::active(cx);
        bar.children(
            items
                .iter()
                .enumerate()
                .map(|(index, item)| item.render(&id, index, theme)),
        )
        .children(children)
    }
}

/// A grouped menu strip for the current view (File/Edit/View, or any set of
/// popup menus).
///
/// This is not the platform ARIA menubar; use [`AppMenuBar`] when window-wide
/// menu registrations and roving arrow-key navigation are needed.
#[must_use]
pub fn menubar(id: impl Into<SharedString>) -> MenuBar {
    MenuBar::new(id)
}

/// A navigation menu: a landmark of links and real popup menus.
#[must_use]
pub fn navigation_menu(id: impl Into<SharedString>, label: impl Into<SharedString>) -> MenuBar {
    let mut menu = MenuBar::new(id).aria_label(label);
    menu.role = Role::Navigation;
    menu
}

/// A tab list with a required selected index and an overflow menu.
///
/// The caller owns the index: re-render with the new value from
/// [`TabBar::on_click`](gamemanager_ui_kit::backend::component::tab::TabBar::on_click).
#[must_use]
pub fn tabs(id: impl Into<ElementId>, selected_index: usize) -> TabBar {
    TabBar::new(id).selected_index(selected_index).menu(true)
}

/// A breadcrumb wrapped in a labelled navigation landmark.
#[derive(IntoElement)]
pub struct BreadcrumbNav {
    id: ElementId,
    label: SharedString,
    style: StyleRefinement,
    inner: Breadcrumb,
    children: Vec<AnyElement>,
}

impl BreadcrumbNav {
    #[must_use]
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            style: StyleRefinement::default(),
            inner: Breadcrumb::new(),
            children: Vec::new(),
        }
    }

    /// Adds one trail item. The last item is presented as the current page.
    #[must_use]
    pub fn item(mut self, item: impl Into<BreadcrumbItem>) -> Self {
        self.inner = self.inner.child(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<BreadcrumbItem>>) -> Self {
        self.inner = self.inner.children(items);
        self
    }

    /// Applies native [`Breadcrumb`] builder methods.
    #[must_use]
    pub fn inner(mut self, configure: impl FnOnce(Breadcrumb) -> Breadcrumb) -> Self {
        self.inner = configure(self.inner);
        self
    }

    #[must_use]
    pub fn inner_mut(&mut self) -> &mut Breadcrumb {
        &mut self.inner
    }
}

impl ParentElement for BreadcrumbNav {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for BreadcrumbNav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for BreadcrumbNav {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            label,
            style,
            inner,
            children,
        } = self;
        gpui::div()
            .id(id)
            .role(Role::Navigation)
            .aria_label(label)
            .refine_style(&style)
            .child(inner)
            .children(children)
    }
}

/// A breadcrumb trail exposed as a navigation landmark.
#[must_use]
pub fn breadcrumb(id: impl Into<ElementId>, label: impl Into<SharedString>) -> BreadcrumbNav {
    BreadcrumbNav::new(id, label)
}

/// Pagination wrapped in a labelled navigation landmark.
///
/// The native [`Pagination`] remains available through [`Self::inner`] and
/// [`Self::inner_mut`] for anything the convenience builders do not cover.
#[derive(IntoElement)]
pub struct PaginationNav {
    id: SharedString,
    label: SharedString,
    style: StyleRefinement,
    inner: Pagination,
    children: Vec<AnyElement>,
}

impl PaginationNav {
    #[must_use]
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        let control_id = ElementId::Name(format!("{}-control", id.as_ref()).into());
        Self {
            id,
            label: label.into(),
            style: StyleRefinement::default(),
            inner: Pagination::new(control_id),
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn current_page(mut self, page: usize) -> Self {
        self.inner = self.inner.current_page(page);
        self
    }

    #[must_use]
    pub fn total_pages(mut self, pages: usize) -> Self {
        self.inner = self.inner.total_pages(pages);
        self
    }

    #[must_use]
    pub fn on_click(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.inner = self.inner.on_click(handler);
        self
    }

    /// Shows only the previous and next controls.
    #[must_use]
    pub fn compact(mut self) -> Self {
        self.inner = self.inner.compact();
        self
    }

    #[must_use]
    pub fn visible_pages(mut self, pages: usize) -> Self {
        self.inner = self.inner.visible_pages(pages);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.inner = self.inner.disabled(disabled);
        self
    }

    /// Applies native [`Pagination`] builder methods.
    #[must_use]
    pub fn inner(mut self, configure: impl FnOnce(Pagination) -> Pagination) -> Self {
        self.inner = configure(self.inner);
        self
    }

    #[must_use]
    pub fn inner_mut(&mut self) -> &mut Pagination {
        &mut self.inner
    }
}

impl Sizable for PaginationNav {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.inner = self.inner.with_size(size);
        self
    }
}

impl ParentElement for PaginationNav {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for PaginationNav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for PaginationNav {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self {
            id,
            label,
            style,
            inner,
            children,
        } = self;
        gpui::div()
            .id(id)
            .role(Role::Navigation)
            .aria_label(label)
            .refine_style(&style)
            .child(inner)
            .children(children)
    }
}

/// A pagination control exposed as a labelled navigation landmark.
#[must_use]
pub fn pagination(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    current_page: usize,
    total_pages: usize,
) -> PaginationNav {
    PaginationNav::new(id, label)
        .current_page(current_page)
        .total_pages(total_pages)
}
