//! Progress values shown inline next to the action that started them.

use gamemanager_api::{Component, ComponentAction, Message, OperationProgress};
use gamemanager_ui_components::feedback::{ProgressState, progress as progress_bar};
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::component::{Sizable as _, StyledExt as _};
use gamemanager_ui_kit::backend::prelude::FluentBuilder as _;
use gamemanager_ui_kit::backend::{
    AnyElement, ElementId, FontWeight, IntoElement, ParentElement as _, Styled as _, px,
};

/// The control that owns the current operation.
///
/// An operation keeps this owner for its whole lifetime, so downloads that are
/// dependencies of an install (for example uv while UMU is installing) report
/// under the initiator instead of jumping to another card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgressScope {
    Component(Component),
    Python,
}

/// The runtime card that should show progress emitted by a message.
///
/// Only real runtime/Python installs and updates are scoped. Wine-prefix
/// preparation emits unscoped `Working` labels and stays in the dialog footer;
/// placing it beside UMU's install button would imply the wrong initiator.
pub(super) fn scope_for(message: &Message) -> Option<ProgressScope> {
    match message {
        Message::Component {
            component,
            action: ComponentAction::Install | ComponentAction::Update,
        } => Some(ProgressScope::Component(*component)),
        Message::InstallPython => Some(ProgressScope::Python),
        _ => None,
    }
}

/// A stable, renderable view of the latest operation update.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgressKind {
    Download,
    Work,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ProgressView {
    pub(super) label: String,
    pub(super) detail: Option<String>,
    /// 0.0–1.0 when the source reports a usable total.
    pub(super) fraction: Option<f32>,
    pub(super) kind: ProgressKind,
}

impl From<OperationProgress> for ProgressView {
    fn from(progress: OperationProgress) -> Self {
        match progress {
            OperationProgress::Downloading {
                artifact,
                downloaded,
                total,
            } => {
                let fraction = total
                    .filter(|total| *total > 0)
                    .map(|total| (downloaded as f32 / total as f32).clamp(0.0, 1.0));
                let detail = match total.filter(|total| *total > 0) {
                    Some(total) => {
                        format!("{} / {}", format_bytes(downloaded), format_bytes(total))
                    }
                    None => format_bytes(downloaded),
                };
                Self {
                    label: format!("Downloading {artifact}"),
                    detail: Some(detail),
                    fraction,
                    kind: ProgressKind::Download,
                }
            }
            OperationProgress::Working { label } => Self {
                label: label.into(),
                detail: None,
                fraction: None,
                kind: ProgressKind::Work,
            },
        }
    }
}

/// A compact progress line designed to sit beside a small action button.
///
/// Its height matches a small button (24px), so showing or hiding it cannot
/// change the height of a settings row.
fn inline_progress(
    id: impl Into<ElementId>,
    progress: &ProgressView,
    theme: &UiTheme,
) -> AnyElement {
    let meta = progress
        .fraction
        .map(|fraction| format!("{:.0}%", fraction * 100.0))
        .or_else(|| progress.detail.clone());
    gpui::div()
        .h_flex()
        .size_full()
        .items_center()
        .gap(px(6.0))
        .child(
            progress_bar(
                id,
                format!(
                    "{} {}",
                    progress.label,
                    progress.detail.as_deref().unwrap_or_default()
                ),
                progress
                    .fraction
                    .map_or(ProgressState::Indeterminate, ProgressState::Fraction),
            )
            .flex_1()
            .small()
            .color(theme.color.accent.hsla()),
        )
        .when_some(meta, |this, meta| {
            this.child(
                gpui::div()
                    .w(px(42.0))
                    .truncate()
                    .text_size(px(theme.text.caption))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.color.text_secondary.hsla())
                    .child(meta),
            )
        })
        .into_any_element()
}

/// The fixed lane that a component or Python card keeps beside its download
/// action.
///
/// The lane is mounted even while idle, so the action cluster and the adjacent
/// description keep exactly the same width when progress arrives. Only the
/// cards that can download reserve it; unrelated tabs pay no width cost.
pub(super) fn progress_lane(
    id: impl Into<ElementId>,
    progress: Option<&ProgressView>,
    theme: &UiTheme,
) -> AnyElement {
    let mut lane = gpui::div()
        .h_flex()
        .h(px(24.0))
        .w(px(96.0))
        .flex_shrink_0()
        .items_center();
    if let Some(progress) = progress {
        lane = lane.child(inline_progress(id, progress, theme));
    }
    lane.into_any_element()
}

pub(super) fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let bytes = bytes as f64;
    if bytes >= GIB {
        format!("{:.1} GiB", bytes / GIB)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes / MIB)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes / KIB)
    } else {
        format!("{bytes:.0} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloading_with_a_total_becomes_determinate() {
        let view = ProgressView::from(OperationProgress::Downloading {
            artifact: "UMU",
            downloaded: 25,
            total: Some(100),
        });
        assert_eq!(view.label, "Downloading UMU");
        assert_eq!(view.fraction, Some(0.25));
    }

    #[test]
    fn unknown_totals_and_working_stay_indeterminate() {
        let unknown = ProgressView::from(OperationProgress::Downloading {
            artifact: "Python",
            downloaded: 2048,
            total: None,
        });
        assert_eq!(unknown.fraction, None);
        assert_eq!(unknown.detail.as_deref(), Some("2.0 KiB"));

        let working = ProgressView::from(OperationProgress::Working {
            label: "Preparing Wine prefix",
        });
        assert_eq!(working.label, "Preparing Wine prefix");
        assert_eq!(working.fraction, None);
    }

    #[test]
    fn only_runtime_installs_and_updates_claim_a_progress_lane() {
        for action in [ComponentAction::Install, ComponentAction::Update] {
            assert_eq!(
                scope_for(&Message::Component {
                    component: Component::Umu,
                    action,
                }),
                Some(ProgressScope::Component(Component::Umu)),
                "{action:?} should show progress beside UMU"
            );
        }
        assert_eq!(
            scope_for(&Message::Component {
                component: Component::Nwjs,
                action: ComponentAction::Remove,
            }),
            None,
            "removal has nothing to download"
        );
        assert_eq!(
            scope_for(&Message::InstallPython),
            Some(ProgressScope::Python)
        );
        assert_eq!(
            scope_for(&Message::PrepareWine),
            None,
            "prefix preparation belongs in the dialog footer, not an install card"
        );
        assert_eq!(
            scope_for(&Message::PrepareWinePrefix { id: "work".into() }),
            None
        );
    }
}
