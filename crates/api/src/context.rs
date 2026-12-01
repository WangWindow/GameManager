//! The single port implemented by the application and consumed by every UI.

use crate::error::ApiError;
use crate::message::{Event, Message};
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
}
