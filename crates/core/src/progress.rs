//! Progress updates emitted by operations that transfer runtime artifacts.

/// One progress update from the current operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationProgress {
    /// Byte counts for a single file. The total is unknown when not reported.
    Downloading {
        artifact: &'static str,
        downloaded: u64,
        total: Option<u64>,
    },
    /// Work for which no measurable fraction is available.
    Working { label: &'static str },
}
