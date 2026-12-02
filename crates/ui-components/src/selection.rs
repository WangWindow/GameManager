//! Selection controls: checkboxes, radios, switches, sliders, and toggles.
//!
//! All wrappers are controlled: the owner supplies the current value and
//! commits the requested value from the callback. GPUI Kit keeps the native
//! keyboard, pointer, and accessibility semantics.

use std::rc::Rc;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::base::{
    LogicalStyledExt as _, Switch as BaseSwitch, SwitchThumb, SwitchTrack, spring,
};
pub use gamemanager_ui_kit::backend::component::button::{
    Toggle as NativeToggle, ToggleGroup as NativeToggleGroup,
};
pub use gamemanager_ui_kit::backend::component::checkbox::Checkbox as NativeCheckbox;
pub use gamemanager_ui_kit::backend::component::radio::{
    Radio as NativeRadio, RadioGroup as NativeRadioGroup,
};
pub use gamemanager_ui_kit::backend::component::slider::Slider as NativeSlider;
pub use gamemanager_ui_kit::backend::component::switch::Switch as NativeSwitch;
use gamemanager_ui_kit::backend::component::{
    ActiveTheme as _, Disableable as _, Icon, StyledExt as _, ThemeStyled as _,
};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    Axis, ElementId, Entity, IntoElement, ParentElement as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, div, px,
};

use crate::theme::{ColorExt as _, active};

pub use gamemanager_ui_kit::backend::component::slider::{
    SliderEvent, SliderState, SliderValue, ValueMapping,
};

type BoolHandler = Rc<dyn Fn(&bool, &mut Window, &mut gpui::App)>;
type IndexHandler = Rc<dyn Fn(usize, &mut Window, &mut gpui::App)>;
type GroupHandler = Rc<dyn Fn(&Vec<bool>, &mut Window, &mut gpui::App)>;

/// A controlled checkbox.
#[derive(Clone, IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    style: StyleRefinement,
    on_change: Option<BoolHandler>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            accessibility_label: None,
            checked: false,
            indeterminate: false,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Announce this name without drawing a second visible label.
    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut checkbox = NativeCheckbox::new(self.id)
            .checked(self.checked)
            .indeterminate(self.indeterminate)
            .disabled(self.disabled);
        if let Some(label) = self.label {
            checkbox = checkbox.label(label);
        }
        if let Some(label) = self.accessibility_label {
            checkbox = checkbox.accessibility_label(label);
        }
        if let Some(handler) = self.on_change {
            checkbox = checkbox.on_change(move |next, window, cx| handler(next, window, cx));
        }
        checkbox.refine_style(&self.style)
    }
}

/// A horizontal or vertical controlled radio group.
#[derive(Clone, IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    items: Vec<SharedString>,
    selected_index: Option<usize>,
    horizontal: bool,
    disabled: bool,
    style: StyleRefinement,
    on_change: Option<IndexHandler>,
}

impl RadioGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            selected_index: None,
            horizontal: false,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub fn item(mut self, label: impl Into<SharedString>) -> Self {
        self.items.push(label.into());
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.items.extend(items.into_iter().map(Into::into));
        self
    }

    #[must_use]
    pub fn selected_index(mut self, index: impl Into<Option<usize>>) -> Self {
        self.selected_index = index.into();
        self
    }

    #[must_use]
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn selected(&self) -> Option<usize> {
        self.selected_index
    }
}

impl Styled for RadioGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RadioGroup {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut group = NativeRadioGroup::new(self.id)
            .selected_index(self.selected_index)
            .disabled(self.disabled)
            .layout(if self.horizontal {
                Axis::Horizontal
            } else {
                Axis::Vertical
            });
        for (index, label) in self.items.into_iter().enumerate() {
            group = group.child(NativeRadio::new(index).label(label));
        }
        if let Some(handler) = self.on_change {
            group = group.on_change(move |index, window, cx| handler(*index, window, cx));
        }
        group.refine_style(&self.style)
    }
}

/// A controlled switch.
#[derive(Clone, IntoElement)]
pub struct Switch {
    id: ElementId,
    label: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    checked: bool,
    disabled: bool,
    style: StyleRefinement,
    on_change: Option<BoolHandler>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            accessibility_label: None,
            checked: false,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Announce this name without drawing a second visible label.
    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = *active(cx);
        let colors = theme.switch_colors();
        let metrics = theme.switch;
        let id = self.id.clone();
        let checked = self.checked;
        let disabled = self.disabled;
        let label = self.label.clone();
        let accessibility_label = self.accessibility_label.clone().or_else(|| label.clone());
        let on_change = self.on_change.clone();

        // Keep one keyed focus handle for Base's focus handling and for the
        // ring painted on the track.
        let focus_handle = window
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let is_focused = focus_handle.is_focused(window);

        let track_width = px(metrics.width);
        let track_height = px(metrics.height);
        let thumb_size = px(metrics.thumb);
        let inset = px(metrics.inset);
        // The transparent border participates in layout, so the visual inset
        // stays `inset` while the focus ring can still tint the edge.
        let padding = inset - px(1.0);
        let radius = track_height;
        let thumb_x = spring(
            (id.clone(), "thumb"),
            if checked {
                track_width - thumb_size - inset * 2.0
            } else {
                px(0.0)
            },
            cx.theme().motion_tokens().spring_move,
            window,
            cx,
        );

        div()
            .refine_style(&self.style)
            .when(disabled, |this| {
                this.text_color(theme.color.text_disabled.hsla())
                    .cursor_not_allowed()
            })
            .child(
                BaseSwitch::new(id.clone())
                    .checked(checked)
                    .disabled(disabled)
                    .track_focus(&focus_handle)
                    .h_flex()
                    .items_center()
                    .gap(px(theme.space.xs))
                    .when_some(accessibility_label, |this, label| {
                        this.accessibility_label(label)
                    })
                    .when_some(on_change, |this, handler| {
                        this.on_change(move |next, _event, window, cx| {
                            handler(&next, window, cx);
                        })
                    })
                    .child(
                        SwitchTrack::new((id.clone(), "track"))
                            .checked(checked)
                            .disabled(disabled)
                            .w(track_width)
                            .h(track_height)
                            .flex_shrink_0()
                            .rounded(radius)
                            .flex_row_dir(cx)
                            .items_center()
                            .border_1()
                            .border_color(cx.theme().transparent)
                            .p(padding)
                            .bg(if checked {
                                colors.track_on.hsla()
                            } else {
                                colors.track_off.hsla()
                            })
                            .when(disabled, |this| {
                                this.bg(if checked {
                                    colors.track_on.hsla().alpha(0.5)
                                } else {
                                    colors.track_off.hsla().alpha(0.5)
                                })
                            })
                            .when(is_focused, |this| this.focus_ring_style(window, cx))
                            .child(
                                SwitchThumb::new(checked)
                                    .disabled(disabled)
                                    .rounded(radius)
                                    .size(thumb_size)
                                    .inset_s(thumb_x, cx)
                                    .bg(if checked {
                                        colors.thumb_on.hsla()
                                    } else {
                                        colors.thumb_off.hsla()
                                    }),
                            ),
                    )
                    .when_some(label, |this, label| {
                        this.child(
                            div()
                                .min_w_0()
                                .line_height(track_height)
                                .text_size(px(theme.text.body))
                                .child(label),
                        )
                    }),
            )
    }
}

/// A slider bound to a native GPUI Kit [`SliderState`].
#[derive(Clone, IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Slider {
    pub fn new(state: &Entity<SliderState>) -> Self {
        Self {
            state: state.clone(),
            disabled: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn state(&self) -> &Entity<SliderState> {
        &self.state
    }
}

impl Styled for Slider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Slider {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut slider = NativeSlider::new(&self.state).disabled(self.disabled);
        if let Some(label) = self.accessibility_label {
            slider = slider.accessibility_label(label);
        }
        slider.refine_style(&self.style)
    }
}

/// A controlled toggle button.
#[derive(Clone, IntoElement)]
pub struct Toggle {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<gamemanager_ui_kit::backend::assets::IconName>,
    checked: bool,
    disabled: bool,
    style: StyleRefinement,
    on_click: Option<BoolHandler>,
}

impl Toggle {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            checked: false,
            disabled: false,
            style: StyleRefinement::default(),
            on_click: None,
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: gamemanager_ui_kit::backend::assets::IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for Toggle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Toggle {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut toggle = NativeToggle::new(self.id)
            .checked(self.checked)
            .disabled(self.disabled);
        if let Some(label) = self.label {
            toggle = toggle.label(label);
        }
        if let Some(icon) = self.icon {
            toggle = toggle.icon(Icon::new(icon).size(px(15.0)));
        }
        if let Some(handler) = self.on_click {
            toggle = toggle.on_click(move |next, window, cx| handler(next, window, cx));
        }
        toggle.refine_style(&self.style)
    }
}

/// A controlled toggle group. Items are labelled here; the owner supplies the
/// current check state and commits the array returned by the callback.
#[derive(Clone, IntoElement)]
pub struct ToggleGroup {
    id: ElementId,
    items: Vec<(
        SharedString,
        Option<gamemanager_ui_kit::backend::assets::IconName>,
    )>,
    checked: Vec<bool>,
    single: bool,
    segmented: bool,
    disabled: bool,
    style: StyleRefinement,
    on_change: Option<GroupHandler>,
}

impl ToggleGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            checked: Vec::new(),
            single: false,
            segmented: false,
            disabled: false,
            style: StyleRefinement::default(),
            on_change: None,
        }
    }

    #[must_use]
    pub fn item(mut self, label: impl Into<SharedString>) -> Self {
        self.items.push((label.into(), None));
        self
    }

    #[must_use]
    pub fn icon_item(
        mut self,
        label: impl Into<SharedString>,
        icon: gamemanager_ui_kit::backend::assets::IconName,
    ) -> Self {
        self.items.push((label.into(), Some(icon)));
        self
    }

    #[must_use]
    pub fn checked(mut self, checked: impl IntoIterator<Item = bool>) -> Self {
        self.checked = checked.into_iter().collect();
        self
    }

    /// At most one item can be checked.
    #[must_use]
    pub fn single(mut self) -> Self {
        self.single = true;
        self
    }

    #[must_use]
    pub fn segmented(mut self) -> Self {
        self.segmented = true;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Vec<bool>, &mut Window, &mut gpui::App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    #[must_use]
    pub fn checked_state(&self) -> &[bool] {
        &self.checked
    }
}

impl Styled for ToggleGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ToggleGroup {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        let mut group = NativeToggleGroup::new(self.id).disabled(self.disabled);
        if self.single {
            group = group.single();
        }
        if self.segmented {
            group = group.segmented();
        }
        for (index, (label, icon)) in self.items.into_iter().enumerate() {
            let mut toggle = NativeToggle::new(index)
                .label(label)
                .checked(self.checked.get(index).copied().unwrap_or(false));
            if let Some(icon) = icon {
                toggle = toggle.icon(Icon::new(icon).size(px(15.0)));
            }
            group = group.child(toggle);
        }
        if let Some(handler) = self.on_change {
            group = group.on_click(move |checked, window, cx| handler(checked, window, cx));
        }
        group.refine_style(&self.style)
    }
}

pub use gamemanager_ui_kit::backend::component::button::{
    Toggle as NativeToggleControl, ToggleGroup as NativeToggleGroupControl,
};
