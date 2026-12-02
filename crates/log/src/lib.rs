//! Small, dependency-light file logger shared by the application and runners.
//!
//! Logging is intentionally simple: one process-wide logger, one append-only
//! file, level filtering, and an optional stderr mirror. Startup and launch
//! failures remain visible even when the desktop has no terminal.

#![forbid(unsafe_code)]

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// Log file relative to the application data root.
pub const LOG_DIRECTORY: &str = "logs";
pub const LOG_FILE: &str = "gamemanager.log";
pub const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// Severity ordered from least to most verbose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl Level {
    pub const ALL: [Self; 5] = [
        Self::Error,
        Self::Warn,
        Self::Info,
        Self::Debug,
        Self::Trace,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Error => "Error",
            Self::Warn => "Warn",
            Self::Info => "Info",
            Self::Debug => "Debug",
            Self::Trace => "Trace",
        }
    }

    /// Reads `GAMEMANAGER_LOG`; an unset or malformed value is ignored.
    pub fn from_env() -> Option<Self> {
        std::env::var("GAMEMANAGER_LOG")
            .ok()
            .and_then(|value| value.parse().ok())
    }
}

impl FromStr for Level {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "error" | "err" => Ok(Self::Error),
            "warn" | "warning" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            _ => Err(()),
        }
    }
}

impl fmt::Display for Level {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Plain logger usable directly in tests or with an isolated directory.
pub struct Logger {
    path: PathBuf,
    file: Mutex<File>,
    level: AtomicU8,
    mirror_stderr: bool,
}

impl Logger {
    /// Opens the log file, rotating a file larger than [`MAX_LOG_BYTES`].
    ///
    /// # Errors
    ///
    /// Returns an error when the log directory or file cannot be created.
    pub fn open(directory: &Path, level: Level, mirror_stderr: bool) -> io::Result<Self> {
        fs::create_dir_all(directory)?;
        let path = directory.join(LOG_FILE);
        rotate(&path)?;
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path,
            file: Mutex::new(file),
            level: AtomicU8::new(level as u8),
            mirror_stderr,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn level(&self) -> Level {
        match self.level.load(Ordering::Relaxed) {
            0 => Level::Error,
            1 => Level::Warn,
            2 => Level::Info,
            3 => Level::Debug,
            _ => Level::Trace,
        }
    }

    pub fn set_level(&self, level: Level) {
        self.level.store(level as u8, Ordering::Relaxed);
    }

    pub fn enabled(&self, level: Level) -> bool {
        level <= self.level()
    }

    /// Truncates the log file and leaves a marker line.
    ///
    /// # Errors
    ///
    /// Returns an error when the file cannot be truncated.
    pub fn clear(&self) -> io::Result<()> {
        let mut file = self
            .file
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        file.flush()
    }

    /// Writes one aligned line when `level` passes the current filter.
    pub fn log(&self, level: Level, target: &str, arguments: fmt::Arguments<'_>) {
        if !self.enabled(level) {
            return;
        }
        let thread = std::thread::current();
        let thread = thread.name().unwrap_or("unnamed");
        let line = format_record(OffsetDateTime::now_utc(), level, target, thread, arguments);
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
        if self.mirror_stderr {
            eprintln!("{line}");
        }
    }
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// Initializes the process logger under `root/logs/gamemanager.log`.
///
/// `GAMEMANAGER_LOG` overrides `level`; `GAMEMANAGER_LOG_STDERR=1` mirrors
/// output to stderr. A second call only updates the level.
///
/// # Errors
///
/// Returns an error when the log directory or file cannot be created.
pub fn init(root: &Path, level: Level) -> io::Result<()> {
    let level = Level::from_env().unwrap_or(level);
    let mirror_stderr = std::env::var_os("GAMEMANAGER_LOG_STDERR").is_some_and(|value| {
        let value = value.to_string_lossy();
        !matches!(value.as_ref(), "" | "0" | "false" | "no")
    });
    init_with(root, level, mirror_stderr)
}

/// Initializes with an explicit stderr policy, primarily for tests or tooling.
///
/// # Errors
///
/// Returns an error when the log directory or file cannot be created.
pub fn init_with(root: &Path, level: Level, mirror_stderr: bool) -> io::Result<()> {
    if let Some(logger) = LOGGER.get() {
        logger.set_level(level);
        return Ok(());
    }
    let logger = Logger::open(&root.join(LOG_DIRECTORY), level, mirror_stderr)?;
    let path = logger.path().to_path_buf();
    let _ = LOGGER.set(logger);
    info!("logging initialized at {}", path.display());
    Ok(())
}

pub fn set_level(level: Level) {
    if let Some(logger) = LOGGER.get() {
        logger.set_level(level);
    }
}

pub fn level() -> Option<Level> {
    LOGGER.get().map(Logger::level)
}

pub fn enabled(level: Level) -> bool {
    LOGGER.get().is_some_and(|logger| logger.enabled(level))
}

pub fn log_path(root: &Path) -> PathBuf {
    root.join(LOG_DIRECTORY).join(LOG_FILE)
}

/// Clears the active log file, if logging is initialized.
///
/// # Errors
///
/// Returns an error when the active log file cannot be truncated.
pub fn clear() -> io::Result<()> {
    if let Some(logger) = LOGGER.get() {
        logger.clear()?;
        logger.log(Level::Info, module_path!(), format_args!("log cleared"));
    }
    Ok(())
}

/// Path of the active logger, or `None` when logging is not initialized.
pub fn current_path() -> Option<PathBuf> {
    LOGGER.get().map(|logger| logger.path().to_path_buf())
}

/// Writes a record through the process logger, if initialized.
pub fn log(level: Level, target: &str, arguments: fmt::Arguments<'_>) {
    if let Some(logger) = LOGGER.get() {
        logger.log(level, target, arguments);
    }
}

/// One record with a UTC timestamp at second precision and aligned columns.
fn format_record(
    timestamp: OffsetDateTime,
    level: Level,
    target: &str,
    thread: &str,
    arguments: fmt::Arguments<'_>,
) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02} {:<5} {:<10} {:<28} {arguments}",
        timestamp.year(),
        u8::from(timestamp.month()),
        timestamp.day(),
        timestamp.hour(),
        timestamp.minute(),
        timestamp.second(),
        level.as_str().to_ascii_uppercase(),
        thread,
        target
    )
}

fn rotate(path: &Path) -> io::Result<()> {
    if fs::metadata(path).is_ok_and(|metadata| metadata.len() > MAX_LOG_BYTES) {
        let previous = path.with_extension("log.1");
        if fs::symlink_metadata(&previous).is_ok() {
            fs::remove_file(&previous)?;
        }
        fs::rename(path, previous)?;
    }
    Ok(())
}

#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        $crate::log($crate::Level::Error, module_path!(), format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        $crate::log($crate::Level::Warn, module_path!(), format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        $crate::log($crate::Level::Info, module_path!(), format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        $crate::log($crate::Level::Debug, module_path!(), format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! trace {
    ($($arg:tt)*) => {
        $crate::log($crate::Level::Trace, module_path!(), format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_filter_and_parse() {
        assert!(Level::Error < Level::Warn);
        assert!(Level::Info < Level::Debug);
        assert_eq!("debug".parse::<Level>(), Ok(Level::Debug));
        assert!("verbose".parse::<Level>().is_err());
        let logger = Logger::open(
            &std::env::temp_dir().join("gm-log-test"),
            Level::Info,
            false,
        )
        .unwrap();
        assert!(logger.enabled(Level::Error));
        assert!(logger.enabled(Level::Info));
        assert!(!logger.enabled(Level::Debug));
        logger.set_level(Level::Trace);
        assert!(logger.enabled(Level::Trace));
    }

    #[test]
    fn records_use_aligned_columns_and_a_timestamp_at_second_precision() {
        let timestamp = time::Date::from_calendar_date(2026, time::Month::January, 2)
            .unwrap()
            .with_hms_milli(3, 4, 5, 345)
            .unwrap()
            .assume_utc();
        let line = format_record(
            timestamp,
            Level::Info,
            "gamemanager_app::service",
            "Worker-12",
            format_args!("preferences saved"),
        );
        assert_eq!(
            line,
            "2026-01-02 03:04:05 INFO  Worker-12  gamemanager_app::service     preferences saved"
        );
        assert_eq!(line.find("preferences"), Some(66));
    }

    #[test]
    fn clearing_truncates_existing_records() {
        let temp = tempfile::tempdir().unwrap();
        let logger = Logger::open(&temp.path().join("logs"), Level::Info, false).unwrap();
        logger.log(Level::Info, "test", format_args!("before clear"));
        logger.clear().unwrap();
        logger.log(Level::Info, "test", format_args!("after clear"));
        let text = fs::read_to_string(logger.path()).unwrap();
        assert!(!text.contains("before clear"), "{text}");
        assert!(text.contains("after clear"), "{text}");
    }

    #[test]
    fn writes_matching_levels_and_rotates_large_files() {
        let temp = tempfile::tempdir().unwrap();
        let directory = temp.path().join("logs");
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join(LOG_FILE);
        fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize + 1]).unwrap();

        let logger = Logger::open(&directory, Level::Info, false).unwrap();
        logger.log(Level::Debug, "test", format_args!("hidden"));
        logger.log(Level::Info, "test", format_args!("visible {}", 7));
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("visible 7"));
        assert!(!text.contains("hidden"));
        assert!(directory.join("gamemanager.log.1").is_file());
    }
    #[test]
    fn level_labels_are_stable_and_all_is_ordered_by_verbosity() {
        assert_eq!(Level::ALL.len(), 5);
        assert_eq!(Level::ALL[0], Level::Error);
        assert_eq!(Level::ALL[4], Level::Trace);
        assert_eq!(Level::Warn.label(), "Warn");
        assert_eq!(Level::Trace.as_str(), "trace");
        assert_eq!(Level::Info.to_string(), "info");
        assert!(Level::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
