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
            cpui::t!("launch-process-started", title = report.title.as_str()).to_string()
        }
        LaunchOutcome::HandedOff => {
            let launcher = if runner == RunnerKind::Umu {
                cpui::t!("launcher-umu")
            } else {
                cpui::t!("launcher-generic")
            };
            cpui::t!(
                "launch-handed-off",
                launcher = launcher.to_string(),
                title = report.title.as_str()
            )
            .to_string()
        }
        LaunchOutcome::Exited { status } => cpui::t!(
            "launch-exited-startup",
            title = report.title.as_str(),
            status = status.as_str()
        )
        .to_string(),
        LaunchOutcome::Unconfirmed => {
            cpui::t!("launch-unconfirmed", title = report.title.as_str()).to_string()
        }
    }
}

/// Only a surviving process can report a later exit.
pub(crate) fn waits_for_exit(outcome: &LaunchOutcome) -> bool {
    !matches!(outcome, LaunchOutcome::Exited { .. })
}

pub(crate) fn runner_actor(runner: RunnerKind) -> &'static str {
    match runner {
        RunnerKind::Native => "actor-native",
        RunnerKind::Nwjs => "actor-nwjs",
        RunnerKind::Umu => "actor-umu",
        RunnerKind::External => "actor-external",
    }
}

pub(crate) fn progress_text(progress: OperationProgress) -> String {
    match progress {
        OperationProgress::Downloading {
            artifact,
            downloaded,
            total: Some(total),
        } if total > 0 => {
            let percent = (downloaded as f64 * 100.0 / total as f64).round() as u64;
            cpui::t!(
                "progress-downloading-percent",
                artifact = artifact,
                percent = percent
            )
            .to_string()
        }
        OperationProgress::Downloading { artifact, .. } => {
            cpui::t!("progress-downloading", artifact = artifact).to_string()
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
                heading: cpui::t!("feedback-launch-failed").to_string(),
                message: cpui::t!(
                    "feedback-launch-failed-message",
                    title = title,
                    actor = cpui::t!(runner_actor(runner)).to_string(),
                    status = exit.status.as_str()
                )
                .to_string(),
                tone: Tone::Danger,
                log,
                missing_entry: None,
            }),
            None,
        )),
        Ok(_) => {
            if runner == RunnerKind::Umu {
                Some((
                    None,
                    Some(cpui::t!("status-umu-session-ended", title = title).to_string()),
                ))
            } else {
                None
            }
        }
        Err(error) => Some((
            Some(LaunchFeedback {
                game_id: id,
                heading: cpui::t!("feedback-launch-unclear").to_string(),
                message: cpui::t!(
                    "feedback-launch-unclear-message",
                    title = title,
                    error = error.message.as_str()
                )
                .to_string(),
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
        crate::locale::use_english();
        let status = launch_status(&report(LaunchOutcome::Started), RunnerKind::Native);
        assert!(status.contains("window not confirmed"));
        assert!(!status.to_lowercase().contains("window opened"));
    }

    #[test]
    fn handed_off_does_not_claim_the_game_started() {
        crate::locale::use_english();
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
