//! Launch report wording and feedback shared by the shell and cards.

use std::path::PathBuf;

use cpui::Tone;

use gamemanager_api::{
    ApiError, LaunchExit, LaunchOutcome, LaunchReport, OperationProgress, RunnerKind,
};

/// A surviving launch that may still report its final exit.
pub(crate) struct PendingLaunch {
    pub(crate) generation: u64,
    pub(crate) id: u64,
    pub(crate) log: Option<PathBuf>,
}

/// One actionable launch message shown above the library.
#[derive(Clone)]
pub(crate) struct LaunchFeedback {
    pub(crate) game_id: u64,
    pub(crate) heading: String,
    pub(crate) message: String,
    pub(crate) tone: Tone,
    pub(crate) log: Option<PathBuf>,
    pub(crate) missing_entry: Option<PathBuf>,
}

/// What the startup observation did and did not confirm. `Started` is a
/// running process, not an observed game window.
pub(crate) fn launch_status(report: &LaunchReport, runner: RunnerKind) -> String {
    match &report.outcome {
        LaunchOutcome::Started => {
            format!("Process started for {}; window not confirmed", report.title)
        }
        LaunchOutcome::HandedOff => {
            let launcher = if runner == RunnerKind::Umu {
                "UMU"
            } else {
                "Launcher"
            };
            format!(
                "{launcher} started for {}; game startup not confirmed",
                report.title
            )
        }
        LaunchOutcome::Exited { status } => {
            format!("{} exited during startup ({status})", report.title)
        }
        LaunchOutcome::Unconfirmed => format!(
            "Process started for {}; startup could not be confirmed",
            report.title
        ),
    }
}

/// Only a surviving process can report a later exit.
pub(crate) fn waits_for_exit(outcome: &LaunchOutcome) -> bool {
    !matches!(outcome, LaunchOutcome::Exited { .. })
}

pub(crate) fn runner_actor(runner: RunnerKind) -> &'static str {
    match runner {
        RunnerKind::Native => "The game",
        RunnerKind::Nwjs => "NW.js",
        RunnerKind::Umu => "UMU",
        RunnerKind::External => "The custom command",
    }
}

pub(crate) fn progress_text(progress: OperationProgress) -> String {
    match progress {
        OperationProgress::Downloading {
            artifact,
            downloaded,
            total: Some(total),
        } if total > 0 => format!(
            "Downloading {artifact}: {:.0}%",
            downloaded as f32 / total as f32 * 100.0
        ),
        OperationProgress::Downloading { artifact, .. } => {
            format!("Downloading {artifact}")
        }
        OperationProgress::Working { label } => label.to_owned(),
    }
}

/// Builds the feedback for an observed process exit.
pub(crate) fn exit_feedback(
    id: u64,
    title: &str,
    runner: RunnerKind,
    log: Option<PathBuf>,
    result: Result<LaunchExit, ApiError>,
) -> Option<(Option<LaunchFeedback>, Option<String>)> {
    match result {
        Ok(exit) if !exit.success => Some((
            Some(LaunchFeedback {
                game_id: id,
                heading: "Launch process failed".into(),
                message: format!(
                    "{}: {} exited with {}.",
                    title,
                    runner_actor(runner),
                    exit.status
                ),
                tone: Tone::Danger,
                log,
                missing_entry: None,
            }),
            None,
        )),
        Ok(_) => {
            if runner == RunnerKind::Umu {
                Some((None, Some(format!("UMU session ended for {title}"))))
            } else {
                None
            }
        }
        Err(error) => Some((
            Some(LaunchFeedback {
                game_id: id,
                heading: "Launch status unclear".into(),
                message: format!(
                    "Could not determine the launch exit status for {title}: {}",
                    error.message
                ),
                tone: Tone::Warning,
                log,
                missing_entry: None,
            }),
            None,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: LaunchOutcome) -> LaunchReport {
        LaunchReport {
            title: "Example".into(),
            outcome,
            log: None,
        }
    }

    #[test]
    fn started_describes_a_process_not_a_window() {
        let status = launch_status(&report(LaunchOutcome::Started), RunnerKind::Native);
        assert!(status.contains("window not confirmed"));
        assert!(!status.to_lowercase().contains("window opened"));
    }

    #[test]
    fn handed_off_does_not_claim_the_game_started() {
        let status = launch_status(&report(LaunchOutcome::HandedOff), RunnerKind::Umu);
        assert!(status.contains("UMU started"));
        assert!(status.contains("game startup not confirmed"));
    }

    #[test]
    fn only_surviving_outcomes_wait_for_the_callback() {
        for outcome in [
            LaunchOutcome::Started,
            LaunchOutcome::HandedOff,
            LaunchOutcome::Unconfirmed,
        ] {
            assert!(waits_for_exit(&outcome));
        }
        assert!(!waits_for_exit(&LaunchOutcome::Exited {
            status: "exit status: 0".into(),
        }));
    }
}
