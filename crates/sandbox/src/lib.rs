//! Isolated per-game profile data and launch environment.

#![forbid(unsafe_code)]

mod context;
mod environment;

pub use context::LaunchContext;
pub use environment::{apply, record, route_output};

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::*;

    fn context(root: &Path, id: u64, record_logs: bool) -> LaunchContext {
        LaunchContext::new(
            root.join("data"),
            root.join("data/profiles").join(id.to_string()),
            record_logs,
        )
    }

    fn variable<'a>(command: &'a Command, key: &str) -> Option<&'a OsStr> {
        command
            .get_envs()
            .find(|(name, _)| *name == OsStr::new(key))
            .and_then(|(_, value)| value)
    }

    #[test]
    fn profile_paths_are_stable_and_wine_is_shared() {
        let context = context(Path::new("/app"), 12, true);
        assert_eq!(context.home(), Path::new("/app/data/profiles/12/home"));
        let temporary = context.temporary();
        assert!(temporary.starts_with("/tmp") || temporary.starts_with("/run"));
        assert!(
            temporary
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("gamemanager-")
        );
        assert_eq!(context.log(), Path::new("/app/data/profiles/12/launch.log"));
        assert_eq!(context.runtime("umu"), Path::new("/app/data/runtimes/umu"));
        assert_eq!(
            context.wine_prefix,
            Path::new("/app/data/runtimes/umu/wine")
        );
        assert_eq!(
            context
                .with_wine_prefix(Path::new("/shared/wine").to_path_buf())
                .wine_prefix,
            Path::new("/shared/wine")
        );
    }

    #[test]
    fn apply_isolates_profile_data_and_leaves_wine_to_the_runner() {
        let temp = tempfile::tempdir().unwrap();
        let context = context(temp.path(), 4, false);
        let mut command = Command::new("/bin/true");
        apply(&mut command, &context).unwrap();

        assert_eq!(variable(&command, "HOME"), Some(context.home().as_os_str()));
        assert_eq!(
            variable(&command, "TMPDIR"),
            Some(context.temporary().as_os_str())
        );
        assert_eq!(
            variable(&command, "XDG_DATA_HOME"),
            Some(context.home().join(".local/share").as_os_str())
        );
        assert!(variable(&command, "WINEPREFIX").is_none());
        assert!(context.home().is_dir());
        assert!(context.temporary().is_dir());
        assert!(!context.wine_prefix.exists());
    }

    #[test]
    fn diagnostics_append_only_when_recording_is_enabled() {
        let temp = tempfile::tempdir().unwrap();
        let recording = context(temp.path(), 3, true);
        fs::create_dir_all(&recording.profile).unwrap();
        fs::write(recording.log(), "existing-output\n").unwrap();
        record(&recording, "launch start").unwrap();
        record(&recording, "process exited status=exit code 2").unwrap();
        let log = fs::read_to_string(recording.log()).unwrap();
        assert!(log.starts_with("existing-output\n"), "{log}");
        assert!(log.contains("[gamemanager] launch start\n"), "{log}");
        assert!(
            log.contains("[gamemanager] process exited status=exit code 2\n"),
            "{log}"
        );

        let discarded = context(temp.path(), 5, false);
        record(&discarded, "hidden").unwrap();
        assert!(!discarded.log().exists());
    }

    #[test]
    fn route_output_appends_both_streams_to_the_profile_log() {
        let temp = tempfile::tempdir().unwrap();
        let context = context(temp.path(), 9, true);
        fs::create_dir_all(&context.profile).unwrap();
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "printf stdout; printf stderr >&2"]);
        route_output(&mut command, &context).unwrap();
        assert!(command.status().unwrap().success());
        let log = fs::read_to_string(context.log()).unwrap();
        assert!(log.contains("stdout"));
        assert!(log.contains("stderr"));
    }
}
