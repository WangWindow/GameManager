//! In-place status, loading indicators, empty states, and transient feedback.

use gamemanager_ui_kit::backend::{ElementId, SharedString};

pub use gamemanager_ui_kit::backend::component::alert::{Alert, AlertVariant};
pub use gamemanager_ui_kit::backend::component::empty::{
    Empty, EmptyContent, EmptyDescription, EmptyHeader, EmptyMedia, EmptyMediaVariant, EmptyTitle,
};
pub use gamemanager_ui_kit::backend::component::notification::{
    Notification as Toast, NotificationType,
};
pub use gamemanager_ui_kit::backend::component::progress::{Progress, ProgressCircle};
pub use gamemanager_ui_kit::backend::component::skeleton::Skeleton;
pub use gamemanager_ui_kit::backend::component::spinner::Spinner;

/// A measurable portion of work, or a stage with an unknown total.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProgressState {
    Indeterminate,
    /// Completion as a fraction from 0.0 to 1.0.
    Fraction(f32),
}

impl ProgressState {
    /// Converts finite fractions to the toolkit's 0–100 scale.
    #[must_use]
    pub fn percent(self) -> Option<f32> {
        match self {
            Self::Fraction(value) if value.is_finite() => Some(value.clamp(0.0, 1.0) * 100.0),
            _ => None,
        }
    }
}

/// A labeled progress bar that respects the platform's reduced motion setting.
#[must_use]
pub fn progress(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    state: ProgressState,
) -> Progress {
    let percent = state.percent();
    Progress::new(id)
        .accessibility_label(label)
        .value(percent.unwrap_or_default())
        .loading(percent.is_none())
}
