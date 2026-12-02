//! The single port implemented by the application and consumed by every UI.

use crate::error::ApiError;
use crate::message::{Event, Message};
use crate::model::LaunchExit;
use gamemanager_core::OperationProgress;

/// In-process request/response boundary.
///
/// Implementations handle validation and persistence. Dispatch is synchronous;
/// interactive clients should call it from a background task.
pub trait Context: Send + Sync {
    fn dispatch(&self, message: Message) -> Result<Event, ApiError>;

    /// Dispatches once, reporting intermediate work on the calling thread.
    ///
    /// Operations without progress support return just their final result.
    fn dispatch_with_progress(
        &self,
        message: Message,
        _progress: &mut dyn FnMut(OperationProgress),
    ) -> Result<Event, ApiError> {
        self.dispatch(message)
    }

    /// Dispatches a launch and reports its final process status once known.
    ///
    /// The callback runs at most once, possibly on a background thread: after
    /// a clean exit during startup, or when a process that survived startup
    /// finally exits or cannot be waited for. A nonzero startup exit is
    /// returned as an error without a callback. Implementations without
    /// monitoring support dispatch normally and never call it.
    fn launch_with_exit(
        &self,
        id: u64,
        _on_exit: Box<dyn FnOnce(Result<LaunchExit, ApiError>) + Send>,
    ) -> Result<Event, ApiError> {
        self.dispatch(Message::Launch { id })
    }
}
