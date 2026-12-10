//! Background work and the typed results sent back to the desktop.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use cpui::{Bitmap, Waker};

use gamemanager_api::{
    ApiError, Context, Event, LaunchError, LaunchExit, LaunchReport, Message, OperationProgress,
    RunnerKind, Snapshot,
};

/// Which message a completed `Job::Message` belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MessageJob {
    Saved,
    Removed,
    Cleared,
    Preferences,
    Profiles,
    Component,
    Python,
    WinePrefix,
    WineTool,
    Scan,
    Import,
    PathsImported,
}

/// Work finished on a background thread, drained by `App::update`.
pub(crate) enum Job {
    Snapshot(Result<Snapshot, ApiError>),
    Message(MessageJob, Result<Event, ApiError>),
    Progress(OperationProgress),
    Launched {
        generation: u64,
        id: u64,
        title: String,
        runner: RunnerKind,
        result: Result<LaunchReport, LaunchError>,
    },
    LaunchExit {
        generation: u64,
        id: u64,
        title: String,
        runner: RunnerKind,
        result: Result<LaunchExit, ApiError>,
    },
    Cover(u64, std::path::PathBuf, Option<Bitmap>),
}

/// Reads the library and runtime state off the UI thread.
pub(crate) fn load_snapshot(context: Arc<dyn Context>, tx: Sender<Job>, waker: Waker) {
    std::thread::spawn(move || {
        let result = context
            .dispatch(Message::Snapshot)
            .and_then(|event| match event {
                Event::Snapshot(snapshot) => Ok(*snapshot),
                _ => Err(ApiError::new(
                    cpui::t!("jobs-unexpected-snapshot").to_string(),
                )),
            });
        let _ = tx.send(Job::Snapshot(result));
        waker.wake();
    });
}

/// Runs one message off-thread, then sends its result and wakes the app.
pub(crate) fn dispatch(
    context: Arc<dyn Context>,
    tx: Sender<Job>,
    waker: Waker,
    message: Message,
    job: MessageJob,
) {
    std::thread::spawn(move || {
        let progress_tx = tx.clone();
        let progress_waker = waker.clone();
        let result = context.dispatch_with_progress(message, &mut |update| {
            let _ = progress_tx.send(Job::Progress(update));
            progress_waker.wake();
        });
        let _ = tx.send(Job::Message(job, result));
        waker.wake();
    });
}

/// Starts a launch and keeps listening for the observed process's final exit.
pub(crate) fn launch(
    context: Arc<dyn Context>,
    tx: Sender<Job>,
    waker: Waker,
    generation: u64,
    id: u64,
    title: String,
    runner: RunnerKind,
) {
    std::thread::spawn(move || {
        let exit_tx = tx.clone();
        let exit_waker = waker.clone();
        let exit_title = title.clone();
        let result = context.launch(
            id,
            Some(Box::new(move |exit| {
                let _ = exit_tx.send(Job::LaunchExit {
                    generation,
                    id,
                    title: exit_title,
                    runner,
                    result: exit,
                });
                exit_waker.wake();
            })),
        );
        let _ = tx.send(Job::Launched {
            generation,
            id,
            title,
            runner,
            result,
        });
        waker.wake();
    });
}

/// Decodes and crops a cover on a worker thread.
pub(crate) fn load_cover(id: u64, path: std::path::PathBuf, tx: Sender<Job>, waker: Waker) {
    std::thread::spawn(move || {
        let bitmap = image::open(&path).ok().and_then(|image| {
            let (width, height) = (image.width(), image.height());
            let target = 3.0 / 4.0;
            let (crop_w, crop_h) = if width as f32 / height as f32 > target {
                ((height as f32 * target) as u32, height)
            } else {
                (width, (width as f32 / target) as u32)
            };
            let left = (width - crop_w) / 2;
            let top = (height - crop_h) / 2;
            let cropped = image.crop_imm(left, top, crop_w, crop_h);
            let resized = cropped
                .resize_exact(480, 640, image::imageops::FilterType::Triangle)
                .to_rgba8();
            Bitmap::from_rgba(480, 640, resized.into_raw())
        });
        let _ = tx.send(Job::Cover(id, path, bitmap));
        waker.wake();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_are_decoded_and_cropped_off_the_ui_thread() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("cover.png");
        image::RgbaImage::from_pixel(300, 100, image::Rgba([10, 20, 30, 255]))
            .save(&path)
            .unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        load_cover(7, path, tx, Waker::new(|| {}));
        let job = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        let Job::Cover(id, _, Some(bitmap)) = job else {
            panic!("decoded cover expected");
        };
        assert_eq!(id, 7);
        assert_eq!(bitmap.size(), (480, 640));
    }

    #[test]
    fn an_undecodable_cover_reports_failure_without_retrying() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("cover.png");
        std::fs::write(&path, b"not a png").unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        load_cover(9, path, tx, Waker::new(|| {}));
        let job = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        let Job::Cover(id, _, None) = job else {
            panic!("decode failure expected");
        };
        assert_eq!(id, 9);
    }
}
