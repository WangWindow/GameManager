//! Read-only discovery and transient review state.

mod entry;
mod inspect;
mod review;
mod walk;

pub use entry::{Candidate, title_for};
pub use gamemanager_config::{MAX_DEPTH, ScanOptions};
pub use review::ReviewRow;
pub use walk::scan;
