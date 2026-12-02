//! Launch coordination, late exit reporting, and startup recovery.
//!
//! The shell only composes the surface this module coordinates. Launches are
//! typed results rather than library messages: a startup report says what was
//! observed, and an optional callback reports the process's final status.

use std::path::PathBuf;

use gamemanager_ui_kit::backend as gpui;
use gamemanager_ui_kit::backend::assets::IconName;
use gamemanager_ui_kit::backend::component::StyledExt as _;
use gamemanager_ui_kit::backend::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Styled as _,
    Window, px,
};

use gamemanager_api::{ApiError, LaunchError, LaunchExit, LaunchOutcome, LaunchReport, RunnerKind};
use gamemanager_ui_components::feedback::NotificationType;
use gamemanager_ui_components::theme::{ColorExt, UiTheme};
use gamemanager_ui_components::{AppButton, Card, Tone, hint, info_callout};

use super::controls::blocked_reason;
use super::forms::EditorRecovery;
use super::shell::Desktop;

/// The one persistent launch message and whatever actions it can offer.
#[derive(Clone, Debug)]
struct LaunchFeedback {
    generation: u64,
    game_id: u64,
    heading: String,
    message: String,
    tone: Tone,
    missing_entry: Option<PathBuf>,
    log: Option<PathBuf>,
}

/// What the startup report told us about the process we are still watching.
struct LaunchAttempt {
    generation: u64,
    game_id: u64,
    title: String,
    runner: RunnerKind,
    reported_status: String,
    log: Option<PathBuf>,
}

/// Launch state owned by the shell but coordinated here.
#[derive(Default)]
pub(super) struct LaunchState {
    generation: u64,
    /// The launch that currently owns the status line, if any.
    status_generation: u64,
    feedback: Option<LaunchFeedback>,
}

impl LaunchState {
    /// Starts a new attempt, clears old feedback, and takes ownership of the
    /// status line. Older exits can still show their own message, but cannot
    /// reclaim this attempt's status line.
    fn begin(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.status_generation = 0;
        self.feedback = None;
        self.generation
    }

    fn record_status(&mut self, generation: u64) {
        self.status_generation = generation;
    }

    fn owns_status(&self, generation: u64) -> bool {
        generation != 0 && self.status_generation == generation
    }

    /// Keeps the latest actionable message. An older exit cannot replace a
    /// newer startup error that is already on screen.
    fn show_feedback(&mut self, feedback: LaunchFeedback) -> bool {
        if self
            .feedback
            .as_ref()
            .is_some_and(|existing| existing.generation > feedback.generation)
        {
            return false;
        }
        self.feedback = Some(feedback);
        true
    }

    /// A successful save is the likely end of a missing-entry recovery.
    pub(super) fn clear_feedback_for(&mut self, game_id: u64) {
        if self
            .feedback
            .as_ref()
            .is_some_and(|feedback| feedback.game_id == game_id)
        {
            self.feedback = None;
        }
    }
}

impl Desktop {
    /// Observes one launch and hands subsequent work to the typed API.
    pub(super) fn launch(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let Some(game) = self.games.iter().find(|game| game.id == id) else {
            self.notify(
                NotificationType::Warning,
                "This game is no longer in the library. Refresh and try again.",
                window,
                cx,
            );
            return;
        };
        if let Some(reason) = blocked_reason(self, game) {
            self.notify(NotificationType::Warning, reason, window, cx);
            return;
        }
        let title = game.title.clone();
        let runner = game.runner;
        let umu = runner == RunnerKind::Umu;
        let generation = self.launch.begin();
        let label = if umu {
            "Starting UMU…"
        } else {
            "Starting game…"
        };
        self.busy = Some(label.into());
        self.error = None;
        cx.notify();

        let (send_exit, receive_exit) = smol::channel::bounded(1);
        let context = self.context.clone();
        let worker = cx.background_spawn(async move {
            context.launch(
                id,
                Some(Box::new(move |exit| {
                    let _ = send_exit.try_send(exit);
                })),
            )
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = worker.await;
            let attempt = this.update_in(cx, |this, window, cx| {
                this.busy = None;
                match result {
                    Ok(report) => {
                        let (kind, status) = report_notice(&report, umu);
                        this.launch.record_status(generation);
                        this.status = status.clone();
                        this.notify(kind, status.clone(), window, cx);
                        cx.notify();
                        // An early clean exit is already reported here; do not
                        // surface it a second time through the exit callback.
                        waits_for_exit(&report.outcome).then(|| LaunchAttempt {
                            generation,
                            game_id: id,
                            title: report.title.clone(),
                            runner,
                            reported_status: status,
                            log: report.log,
                        })
                    }
                    Err(LaunchError {
                        message,
                        missing_entry,
                        log,
                    }) => {
                        this.status = format!("Could not start {title}");
                        this.launch.show_feedback(LaunchFeedback {
                            generation,
                            game_id: id,
                            heading: format!("Couldn’t start {title}"),
                            message,
                            tone: Tone::Danger,
                            missing_entry,
                            log,
                        });
                        cx.notify();
                        None
                    }
                }
            });
            let Ok(Some(attempt)) = attempt else {
                return;
            };
            let Ok(exit) = receive_exit.recv().await else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.report_launch_exit(&attempt, exit, window, cx);
            });
        })
        .detach();
    }

    /// Opens the game editor, pointing at the missing entry when one was given.
    pub(super) fn open_launch_feedback_editor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || self.dialog.is_some() {
            return;
        }
        let Some(feedback) = self.launch.feedback.clone() else {
            return;
        };
        if !self.games.iter().any(|game| game.id == feedback.game_id) {
            self.launch.feedback = None;
            self.status = "That game is no longer in the library.".into();
            cx.notify();
            return;
        }
        let recovery = feedback
            .missing_entry
            .map(|missing_entry| EditorRecovery { missing_entry });
        self.open_editor_recovery(Some(feedback.game_id), recovery, window, cx);
    }

    pub(super) fn dismiss_launch_feedback(&mut self, cx: &mut Context<Self>) {
        self.launch.feedback = None;
        cx.notify();
    }

    /// Reveals a recorded log, or explains that the file is gone.
    pub(super) fn open_launch_log(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if path.is_file() {
            cx.reveal_path(&path);
        } else {
            self.notify(
                NotificationType::Info,
                "That launch log is no longer available.",
                window,
                cx,
            );
        }
    }

    /// Opens the conventional per-profile launch log for one game.
    pub(super) fn reveal_launch_log(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.games.iter().find(|game| game.id == id) else {
            return;
        };
        let path = game.profile.join("launch.log");
        if path.is_file() {
            cx.reveal_path(&path);
        } else {
            self.notify(
                NotificationType::Info,
                "No launch log has been recorded for this game.",
                window,
                cx,
            );
        }
    }

    fn report_launch_exit(
        &mut self,
        attempt: &LaunchAttempt,
        exit: Result<LaunchExit, ApiError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match exit {
            Ok(exit) if !exit.success => {
                let message = format!(
                    "{}: {} exited with {}.",
                    attempt.title,
                    runner_actor(attempt.runner),
                    exit.status
                );
                self.show_exit_feedback(
                    attempt,
                    "Launch process failed",
                    message,
                    Tone::Danger,
                    cx,
                );
            }
            Ok(_) if attempt.runner == RunnerKind::Umu => {
                let message = format!("UMU session ended for {}", attempt.title);
                if self.launch.owns_status(attempt.generation)
                    && self.status == attempt.reported_status
                {
                    self.status = message.clone();
                }
                self.notify(NotificationType::Info, message, window, cx);
                cx.notify();
            }
            // A successful exit is normal for a game the user closed.
            Ok(_) => {}
            Err(error) => {
                let message = format!(
                    "Could not determine the launch exit status for {}: {error}",
                    attempt.title
                );
                self.show_exit_feedback(
                    attempt,
                    "Launch status unclear",
                    message,
                    Tone::Warning,
                    cx,
                );
            }
        }
    }

    fn show_exit_feedback(
        &mut self,
        attempt: &LaunchAttempt,
        heading: &str,
        message: String,
        tone: Tone,
        cx: &mut Context<Self>,
    ) {
        let accepted = self.launch.show_feedback(LaunchFeedback {
            generation: attempt.generation,
            game_id: attempt.game_id,
            heading: heading.into(),
            message: message.clone(),
            tone,
            missing_entry: None,
            log: attempt.log.clone(),
        });
        if !accepted {
            return;
        }
        // Keep the detail visible, but never replace a newer operation's
        // status text with this older attempt's exit.
        if self.launch.owns_status(attempt.generation) && self.status == attempt.reported_status {
            self.status = message;
        }
        cx.notify();
    }
}

/// The persistent launch surface, placed with the library content.
pub(super) fn launch_surface(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
) -> Option<AnyElement> {
    app.launch
        .feedback
        .as_ref()
        .map(|feedback| feedback_card(app, view, theme, feedback))
}

fn feedback_card(
    app: &Desktop,
    view: &Entity<Desktop>,
    theme: &UiTheme,
    feedback: &LaunchFeedback,
) -> AnyElement {
    let dismiss = view.clone();
    let settings = view.clone();
    let log_action = view.clone();
    let missing = feedback.missing_entry.is_some();
    let mut actions = gpui::div()
        .h_flex()
        .w_full()
        .flex_wrap()
        .items_center()
        .gap(px(8.0))
        .child(
            AppButton::new("launch-feedback-settings")
                .label(if missing {
                    "Locate entry…"
                } else {
                    "Game settings"
                })
                .icon(if missing {
                    IconName::FileSearch
                } else {
                    IconName::Settings2
                })
                .primary()
                .small()
                .disabled(app.busy())
                .aria_label(if missing {
                    "Locate the missing game entry"
                } else {
                    "Open game settings"
                })
                .on_click(move |_, window, cx| {
                    settings.update(cx, |this, cx| {
                        this.open_launch_feedback_editor(window, cx);
                    });
                }),
        );
    if let Some(log) = feedback.log.clone() {
        actions = actions.child(
            AppButton::new("launch-feedback-log")
                .label("Open launch log")
                .icon(IconName::FileText)
                .outline()
                .small()
                .aria_label("Open launch log")
                .on_click(move |_, window, cx| {
                    let log = log.clone();
                    log_action.update(cx, |this, cx| {
                        this.open_launch_log(log, window, cx);
                    });
                }),
        );
    }

    let mut body = gpui::div()
        .v_flex()
        .w_full()
        .gap(px(8.0))
        .child(
            gpui::div()
                .h_flex()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    gpui::div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme.text.body))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(theme.color.text.hsla())
                        .child(feedback.heading.clone()),
                )
                .child(
                    AppButton::new("launch-dismiss-feedback")
                        .icon(IconName::X)
                        .small()
                        .aria_label("Dismiss launch message")
                        .on_click(move |_, _, cx| {
                            dismiss.update(cx, |this, cx| this.dismiss_launch_feedback(cx));
                        }),
                ),
        )
        .child(info_callout(theme, feedback.tone, feedback.message.clone()));
    if feedback.log.is_none() && !app.preferences.record_logs {
        body = body.child(hint(
            theme,
            "Launch logs are off. Turn on “Record launch output” in Settings to capture one next time.",
        ));
    }
    body = body.child(actions);

    Card::new()
        .border_color(feedback.tone.color(theme).alpha(0.55))
        .child(body)
        .into_any_element()
}

/// One line that states exactly what the startup observation did and did not
/// confirm. `Started` is a running process, not an observed window.
fn report_notice(report: &LaunchReport, umu: bool) -> (NotificationType, String) {
    match &report.outcome {
        LaunchOutcome::Started => (
            NotificationType::Info,
            format!("Process started for {}; window not confirmed", report.title),
        ),
        LaunchOutcome::HandedOff => {
            let launcher = if umu { "UMU" } else { "Launcher" };
            (
                NotificationType::Info,
                format!(
                    "{launcher} started for {}; game startup not confirmed",
                    report.title
                ),
            )
        }
        LaunchOutcome::Exited { status } => (
            NotificationType::Info,
            format!("{} exited during startup ({status})", report.title),
        ),
        LaunchOutcome::Unconfirmed => (
            NotificationType::Warning,
            format!(
                "Process started for {}; startup could not be confirmed",
                report.title
            ),
        ),
    }
}

/// Only a surviving process can produce a later exit report.
fn waits_for_exit(outcome: &LaunchOutcome) -> bool {
    !matches!(outcome, LaunchOutcome::Exited { .. })
}

fn runner_actor(runner: RunnerKind) -> &'static str {
    match runner {
        RunnerKind::Native => "The game",
        RunnerKind::Nwjs => "NW.js",
        RunnerKind::Umu => "UMU",
        RunnerKind::External => "The custom command",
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

    fn feedback(generation: u64, heading: &str) -> LaunchFeedback {
        LaunchFeedback {
            generation,
            game_id: 1,
            heading: heading.into(),
            message: "message".into(),
            tone: Tone::Danger,
            missing_entry: None,
            log: None,
        }
    }

    #[test]
    fn started_describes_a_process_not_a_window() {
        let (kind, message) = report_notice(&report(LaunchOutcome::Started), false);
        assert!(matches!(kind, NotificationType::Info));
        assert!(message.contains("window not confirmed"));
        assert!(!message.to_lowercase().contains("window opened"));
    }

    #[test]
    fn handed_off_does_not_claim_the_game_started() {
        let (kind, message) = report_notice(&report(LaunchOutcome::HandedOff), true);
        assert!(matches!(kind, NotificationType::Info));
        assert!(message.contains("UMU started"));
        assert!(message.contains("game startup not confirmed"));
    }

    #[test]
    fn early_exit_is_information_and_does_not_wait_for_a_duplicate_callback() {
        let early = report(LaunchOutcome::Exited {
            status: "exit status: 0".into(),
        });
        let (kind, message) = report_notice(&early, false);
        assert!(matches!(kind, NotificationType::Info));
        assert!(message.contains("exited during startup"));
        assert!(!waits_for_exit(&early.outcome));

        for outcome in [
            LaunchOutcome::Started,
            LaunchOutcome::HandedOff,
            LaunchOutcome::Unconfirmed,
        ] {
            assert!(waits_for_exit(&outcome));
        }
    }

    #[test]
    fn unconfirmed_startup_is_a_warning_but_not_a_failure() {
        let (kind, message) = report_notice(&report(LaunchOutcome::Unconfirmed), false);
        assert!(matches!(kind, NotificationType::Warning));
        assert!(message.contains("startup could not be confirmed"));
    }

    #[test]
    fn a_new_attempt_takes_status_ownership_from_the_old_one() {
        let mut state = LaunchState::default();
        let first = state.begin();
        assert!(!state.owns_status(first));
        state.record_status(first);
        assert!(state.owns_status(first));

        let second = state.begin();
        assert!(!state.owns_status(first));
        assert!(!state.owns_status(second));
        state.record_status(second);
        assert!(!state.owns_status(first));
        assert!(state.owns_status(second));
    }

    #[test]
    fn starting_an_attempt_clears_old_feedback() {
        let mut state = LaunchState::default();
        let first = state.begin();
        assert!(state.show_feedback(feedback(first, "Couldn’t start Example")));
        let _ = state.begin();
        assert!(state.feedback.is_none());
    }

    #[test]
    fn an_older_exit_does_not_replace_newer_startup_feedback() {
        let mut state = LaunchState::default();
        assert!(state.show_feedback(feedback(2, "Couldn’t start Example")));
        assert!(!state.show_feedback(feedback(1, "Launch ended")));
        assert_eq!(
            state
                .feedback
                .as_ref()
                .map(|feedback| feedback.heading.as_str()),
            Some("Couldn’t start Example")
        );
    }
}
