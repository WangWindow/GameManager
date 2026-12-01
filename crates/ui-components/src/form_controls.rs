//! Form controls: text, fields, native select, OTP, and adapted stateful
//! select/combobox/calendar controls.
//!
//! The wrappers keep GPUI Kit's native state machines and keyboard/IME
//! semantics. They add project defaults, a single style hook, and small
//! constructors where the native component needs a state entity.

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::component::button::Button;
use gamemanager_ui_kit::backend::component::input::{
    Input, InputState, OtpInput, OtpState, Textarea, TextareaState,
};
use gamemanager_ui_kit::backend::component::menu::{DropdownMenu as _, PopupMenuItem};
use gamemanager_ui_kit::backend::component::{Disableable as _, Icon, StyledExt as _};
use gamemanager_ui_kit::backend::{
    AnyElement, App, Entity, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, px,
};

pub use gamemanager_ui_kit::backend::component::IndexPath;
pub use gamemanager_ui_kit::backend::component::calendar::{
    Calendar, CalendarEvent, CalendarState, Date, Matcher,
};
pub use gamemanager_ui_kit::backend::component::combobox::{
    Combobox, ComboboxEvent, ComboboxState,
};
pub use gamemanager_ui_kit::backend::component::date_picker::{DatePicker, DatePickerState};
pub use gamemanager_ui_kit::backend::component::form::{Field as NativeField, Form};
pub use gamemanager_ui_kit::backend::component::input::{
    InputEvent, InputGroup, InputGroupAddon, InputGroupAddonAlignment, InputGroupButton,
    InputGroupInput, InputGroupText, InputGroupTextarea, OtpEvent,
};
pub use gamemanager_ui_kit::backend::component::label::Label;
pub use gamemanager_ui_kit::backend::component::searchable_list::{
    SearchableListDelegate, SearchableListItem, SearchableVec,
};
pub use gamemanager_ui_kit::backend::component::select::{
    Select as StatefulSelect, SelectEvent, SelectState,
};

use crate::theme::{ColorExt, active};

type IndexHandler = Rc<dyn Fn(usize, &mut Window, &mut gpui::App)>;

/// A single-line text input with project defaults.
#[derive(IntoElement)]
pub struct TextInput {
    state: Entity<InputState>,
    aria_label: Option<SharedString>,
    disabled: bool,
    readonly: bool,
    cleanable: bool,
    prefix: Option<AnyElement>,
    suffix: Option<AnyElement>,
    style: StyleRefinement,
}

impl TextInput {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            aria_label: None,
            disabled: false,
            readonly: false,
            cleanable: false,
            prefix: None,
            suffix: None,
            style: StyleRefinement::default(),
        }
    }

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

    #[must_use]
    pub fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    #[must_use]
    pub fn cleanable(mut self, cleanable: bool) -> Self {
        self.cleanable = cleanable;
        self
    }

    #[must_use]
    pub fn prefix(mut self, prefix: impl IntoElement) -> Self {
        self.prefix = Some(prefix.into_any_element());
        self
    }

    #[must_use]
    pub fn suffix(mut self, suffix: impl IntoElement) -> Self {
        self.suffix = Some(suffix.into_any_element());
        self
    }

    #[must_use]
    pub fn state(&self) -> &Entity<InputState> {
        &self.state
    }
}

impl Styled for TextInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TextInput {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = active(cx);
        let mut input = Input::new(&self.state)
            .disabled(self.disabled)
            .readonly(self.readonly)
            .cleanable(self.cleanable)
            .h(theme.control_height)
            .text_size(px(theme.text.body));
        if let Some(label) = self.aria_label {
            input = input.aria_label(label);
        }
        if let Some(prefix) = self.prefix {
            input = input.prefix(prefix);
        }
        if let Some(suffix) = self.suffix {
            input = input.suffix(suffix);
        }
        input.refine_style(&self.style)
    }
}

/// A multi-line text input with project defaults.
#[derive(Clone, IntoElement)]
pub struct TextArea {
    state: Entity<TextareaState>,
    aria_label: Option<SharedString>,
    disabled: bool,
    style: StyleRefinement,
}

impl TextArea {
    pub fn new(state: &Entity<TextareaState>) -> Self {
        Self {
            state: state.clone(),
            aria_label: None,
            disabled: false,
            style: StyleRefinement::default(),
        }
    }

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

    #[must_use]
    pub fn state(&self) -> &Entity<TextareaState> {
        &self.state
    }
}

impl Styled for TextArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TextArea {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut textarea = Textarea::new(&self.state).disabled(self.disabled);
        if let Some(label) = self.aria_label {
            textarea = textarea.aria_label(label);
        }
        textarea.refine_style(&self.style)
    }
}

/// A labelled form row. Compose any control with it, including input groups,
/// selects, and switches.
#[derive(Default, IntoElement)]
pub struct Field {
    label: Option<SharedString>,
    description: Option<SharedString>,
    error: Option<SharedString>,
    required: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Field {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    #[must_use]
    pub fn label_text(&self) -> Option<&str> {
        self.label.as_deref()
    }

    #[must_use]
    pub fn description_text(&self) -> Option<&str> {
        self.description.as_deref()
    }

    #[must_use]
    pub fn error_text(&self) -> Option<&str> {
        self.error.as_deref()
    }

    #[must_use]
    pub fn is_required(&self) -> bool {
        self.required
    }
}

impl Styled for Field {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *active(cx);
        let mut content = gpui::div()
            .v_flex()
            .w_full()
            .gap(px(6.0))
            .refine_style(&self.style);
        if let Some(label) = self.label {
            let mut label_row = gpui::div().h_flex().items_center().gap(px(4.0)).child(
                gpui::div()
                    .text_size(px(theme.text.label))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.color.text_secondary.hsla())
                    .child(label),
            );
            if self.required {
                label_row = label_row.child(
                    gpui::div()
                        .text_size(px(theme.text.label))
                        .text_color(theme.color.danger_text.hsla())
                        .child("*"),
                );
            }
            content = content.child(label_row);
        }
        content = content.children(self.children);
        if let Some(error) = self.error {
            content = content.child(
                gpui::div()
                    .text_size(px(theme.text.caption))
                    .text_color(theme.color.danger_text.hsla())
                    .child(error),
            );
        } else if let Some(description) = self.description {
            content = content.child(
                gpui::div()
                    .text_size(px(theme.text.caption))
                    .line_height(px(17.0))
                    .text_color(theme.color.text_tertiary.hsla())
                    .child(description),
            );
        }
        content
    }
}

/// A small, state-free native select trigger backed by GPUI Kit's menu.
#[derive(Clone, IntoElement)]
pub struct NativeSelect {
    id: gpui::ElementId,
    value: Option<SharedString>,
    placeholder: SharedString,
    accessibility_label: Option<SharedString>,
    items: Vec<SharedString>,
    disabled: bool,
    style: StyleRefinement,
    on_select: Option<IndexHandler>,
}

impl NativeSelect {
    pub fn new(id: impl Into<gpui::ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            placeholder: "Select…".into(),
            accessibility_label: None,
            items: Vec::new(),
            disabled: false,
            style: StyleRefinement::default(),
            on_select: None,
        }
    }

    #[must_use]
    pub fn item(mut self, item: impl Into<SharedString>) -> Self {
        self.items.push(item.into());
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_select(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn selected_value(&self) -> Option<&SharedString> {
        self.value.as_ref()
    }

    #[must_use]
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

impl Styled for NativeSelect {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for NativeSelect {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = active(cx);
        let label = self
            .value
            .clone()
            .unwrap_or_else(|| self.placeholder.clone());
        let selected = self.value.clone();
        let items = self.items;
        let on_select = self.on_select;
        let mut button = Button::new(self.id)
            .label(label.clone())
            .outline()
            .dropdown_caret(true)
            .disabled(self.disabled)
            .h(theme.control_height)
            .text_size(px(theme.text.body));
        if let Some(accessibility_label) = self.accessibility_label {
            button = button.accessibility_label(accessibility_label);
        }
        button = button.refine_style(&self.style);
        button.dropdown_menu(move |menu, _, _| {
            let mut menu = menu;
            for (index, item) in items.iter().enumerate() {
                let handler = on_select.clone();
                menu = menu.item(
                    PopupMenuItem::new(item.clone())
                        .checked(selected.as_ref() == Some(item))
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &handler {
                                handler(index, window, cx);
                            }
                        }),
                );
            }
            menu
        })
    }
}

/// A fixed-length OTP input preserving GPUI Kit's native keyboard and IME path.
#[derive(Clone, IntoElement)]
pub struct OneTimeCode {
    state: Entity<OtpState>,
    groups: usize,
    disabled: bool,
    style: StyleRefinement,
}

impl OneTimeCode {
    pub fn new(state: &Entity<OtpState>) -> Self {
        Self {
            state: state.clone(),
            groups: 2,
            disabled: false,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn groups(mut self, groups: usize) -> Self {
        self.groups = groups.max(1);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn state(&self) -> &Entity<OtpState> {
        &self.state
    }
}

impl Styled for OneTimeCode {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OneTimeCode {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        gpui::div().refine_style(&self.style).child(
            OtpInput::new(&self.state)
                .groups(self.groups)
                .disabled(self.disabled),
        )
    }
}

/// A compact text field with a leading icon, useful for search and filters.
pub fn search_input(
    state: &Entity<InputState>,
    icon: gamemanager_ui_kit::backend::assets::IconName,
    aria_label: impl Into<SharedString>,
) -> TextInput {
    TextInput::new(state)
        .aria_label(aria_label)
        .cleanable(true)
        .prefix(Icon::new(icon).size(px(15.0)))
}
