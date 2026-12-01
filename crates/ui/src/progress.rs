//! Progress values shown in the desktop's operation strip.

use gamemanager_api::OperationProgress;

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
}
