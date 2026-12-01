//! Controls for lists, tables, data visualization, and media.

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::{Icon, StyledExt as _};
use gamemanager_ui_kit::backend::{
    App, ElementId, Entity, IntoElement, RenderOnce, SharedString, Styled as _, Window, px,
};

use crate::composition::Item;
use crate::surface::{Tone, badge};
use crate::theme::active;

pub use gamemanager_ui_kit::backend::component::attachment::{Attachment, AttachmentStatus};
pub use gamemanager_ui_kit::backend::component::avatar::{Avatar, AvatarGroup};
pub use gamemanager_ui_kit::backend::component::bubble::{Bubble, BubbleContent, BubbleGroup};
pub use gamemanager_ui_kit::backend::component::carousel::{
    Carousel, CarouselContent, CarouselEvent, CarouselItem, CarouselNext, CarouselPagination,
    CarouselPrevious, CarouselState,
};
pub use gamemanager_ui_kit::backend::component::chart::{
    AreaChart, BarChart, CandlestickChart, LineChart, PieChart, RadarChart, SankeyChart,
};
pub use gamemanager_ui_kit::backend::component::list::{List, ListDelegate, ListState};
pub use gamemanager_ui_kit::backend::component::marker::{
    Marker, MarkerContent, MarkerIcon, MarkerVariant,
};
pub use gamemanager_ui_kit::backend::component::message::{
    Message, MessageAlignment, MessageAvatar, MessageContent, MessageFooter, MessageGroup,
    MessageHeader,
};
pub use gamemanager_ui_kit::backend::component::message_scroller::{
    MessageScroller, MessageScrollerState,
};
pub use gamemanager_ui_kit::backend::component::questionnaire::{
    Questionnaire, QuestionnaireChoice, QuestionnaireChoices, QuestionnaireItem,
    QuestionnaireProgress, QuestionnaireState,
};
pub use gamemanager_ui_kit::backend::component::table::{
    Column, DataTable, Table, TableBody, TableCell, TableDelegate, TableFooter, TableHead,
    TableHeader, TableRow, TableState,
};

/// An interactive table with a bordered surface and a required accessible name.
#[must_use]
pub fn data_table<D: TableDelegate>(
    state: &Entity<TableState<D>>,
    label: impl Into<SharedString>,
) -> DataTable<D> {
    DataTable::new(state)
        .accessibility_label(label)
        .bordered(true)
}

/// A native carousel with an accessible name for its slides and navigation.
#[must_use]
pub fn carousel(
    id: impl Into<ElementId>,
    state: &Entity<CarouselState>,
    label: impl Into<SharedString>,
) -> Carousel {
    Carousel::new(id, state).accessibility_label(label)
}

/// Status of a trace step. Status text is supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceStatus {
    Pending,
    Running,
    Complete,
    Failed,
}

impl TraceStatus {
    fn tone(self) -> Tone {
        match self {
            Self::Pending => Tone::Neutral,
            Self::Running => Tone::Info,
            Self::Complete => Tone::Success,
            Self::Failed => Tone::Danger,
        }
    }
}

/// One step in an operation log. Wrap a line in a disclosure or link when it
/// has a detail view; a plain line never takes keyboard focus.
#[derive(IntoElement)]
pub struct TraceLine {
    item: Item,
    icon: Option<IconName>,
    status: Option<(TraceStatus, SharedString)>,
}

impl TraceLine {
    #[must_use]
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            item: Item::new(title),
            icon: None,
            status: None,
        }
    }

    #[must_use]
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.item = self.item.detail(detail);
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    #[must_use]
    pub fn status(mut self, status: TraceStatus, text: impl Into<SharedString>) -> Self {
        self.status = Some((status, text.into()));
        self
    }
}

impl RenderOnce for TraceLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = active(cx);
        let mut item = self.item;
        if let Some(icon) = self.icon {
            item = item.leading(
                Icon::new(icon)
                    .size(px(theme.text.subtitle))
                    .text_color(Tone::Neutral.color(theme)),
            );
        }
        if let Some((status, text)) = self.status {
            item = item.trailing(badge(theme, status.tone(), text));
        }
        item
    }
}

/// The composable container for plain, interactive, or nested trace lines.
#[must_use]
pub fn trace() -> gamemanager_ui_kit::backend::Div {
    gamemanager_ui_kit::backend::div()
        .v_flex()
        .w_full()
        .min_w_0()
        .gap(px(2.0))
}
