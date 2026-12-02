//! The single port implemented by the application and consumed by every UI.

use crate::error::ApiError;
use crate::launch::{LaunchError, LaunchExitCallback, LaunchReport};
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

    /// Launches one game and returns the initial process observation.
    ///
    /// If supplied, the callback runs at most once, possibly before this method
    /// returns for a clean early exit, or later on a background thread.
    ///
    /// # Errors
    ///
    /// Returns a startup failure with available recovery information, without
    /// invoking the callback.
    fn launch(
        &self,
        id: u64,
        on_exit: Option<LaunchExitCallback>,
    ) -> Result<LaunchReport, LaunchError>;
}
