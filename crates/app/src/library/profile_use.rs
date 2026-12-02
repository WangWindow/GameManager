//! Serializes game spawn and profile deletion across desktop and CLI processes.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Child, Command};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

const RECORD: &str = ".gamemanager-processes.toml";

/// Keep the lock outside the removable profile tree so its inode is stable.
pub(crate) struct ProfileUse {
    _lock: File,
}

impl ProfileUse {
    pub(crate) fn lock(root: &Path) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("profile-use.lock"))?;
        lock.lock()?;
        Ok(Self { _lock: lock })
    }

    /// Records the observed child before another caller may delete the profile.
    /// The record outlives a CLI invocation, unlike a reaper-held file lock.
    pub(crate) fn spawn(self, profile: &Path, command: &mut Command) -> io::Result<Child> {
        let host = ProcessView::current()?;
        let processes = Processes::load(profile)?.running_in(&host)?;
        let mut child = command.spawn()?;
        if let Err(error) = Self::record(profile, &mut child, host, processes) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::other(format!(
                "could not track the game's profile use: {error}"
            )));
        }
        Ok(child)
    }

    pub(super) fn check_deletion(&self, profile: &Path) -> io::Result<()> {
        let processes = Processes::load(profile)
            .and_then(Processes::running)
            .map_err(|error| io::Error::other(format!("could not verify profile use: {error}")))?;
        if processes.is_empty() {
            Ok(())
        } else {
            Err(io::Error::other(
                "a process launched by GameManager is still using this profile; close it and try again",
            ))
        }
    }

    fn record(
        profile: &Path,
        child: &mut Child,
        host: ProcessView,
        mut processes: Vec<Process>,
    ) -> io::Result<()> {
        let observed = match observe(child.id()) {
            Ok(Some(observed)) => observed,
            _ if child.try_wait()?.is_some() => return Ok(()),
            Err(error) => return Err(error),
            Ok(None) => {
                return Err(io::Error::other(
                    "the started process could not be observed",
                ));
            }
        };
        if !observed.running {
            return Ok(());
        }
        processes.push(Process {
            pid: child.id(),
            start_ticks: observed.start_ticks,
        });
        Processes { host, processes }.save(profile)
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Processes {
    host: ProcessView,
    processes: Vec<Process>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Process {
    pid: u32,
    start_ticks: u64,
}

impl Processes {
    fn load(profile: &Path) -> io::Result<Self> {
        let path = profile.join(RECORD);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                toml::from_str(&fs::read_to_string(path)?).map_err(io::Error::other)
            }
            Ok(_) => Err(io::Error::other("invalid profile process record")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    fn save(&self, profile: &Path) -> io::Result<()> {
        let text = toml::to_string(self).map_err(io::Error::other)?;
        let mut temp = NamedTempFile::new_in(profile)?;
        temp.write_all(text.as_bytes())?;
        temp.as_file().sync_all()?;
        temp.persist(profile.join(RECORD))
            .map_err(|error| error.error)?;
        Ok(())
    }

    fn running(self) -> io::Result<Vec<Process>> {
        if self.processes.is_empty() {
            return Ok(Vec::new());
        }
        self.running_in(&ProcessView::current()?)
    }

    fn running_in(self, host: &ProcessView) -> io::Result<Vec<Process>> {
        if self.processes.is_empty() || self.host.boot != host.boot {
            return Ok(Vec::new());
        }
        if self.host.namespace != host.namespace {
            return Err(io::Error::other(
                "cannot check this profile's recorded processes from a different PID namespace",
            ));
        }
        let mut running = Vec::new();
        for process in self.processes {
            if observe(process.pid)?.is_some_and(|current| {
                current.running && current.start_ticks == process.start_ticks
            }) {
                running.push(process);
            }
        }
        Ok(running)
    }
}

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProcessView {
    boot: String,
    namespace: String,
}

impl ProcessView {
    fn current() -> io::Result<Self> {
        if fs::read_link("/proc/self")? != Path::new(&std::process::id().to_string()) {
            return Err(io::Error::other(
                "/proc does not show the current PID namespace",
            ));
        }
        Ok(Self {
            boot: fs::read_to_string("/proc/sys/kernel/random/boot_id")?
                .trim()
                .to_owned(),
            namespace: fs::read_link("/proc/self/ns/pid")?
                .to_string_lossy()
                .into_owned(),
        })
    }
}

struct Observation {
    running: bool,
    start_ticks: u64,
}

fn observe(pid: u32) -> io::Result<Option<Observation>> {
    let stat = match fs::read(format!("/proc/{pid}/stat")) {
        Ok(stat) => stat,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    parse_stat(&String::from_utf8_lossy(&stat)).map(Some)
}

fn parse_stat(stat: &str) -> io::Result<Observation> {
    let invalid = || io::Error::other("could not read process identity");
    // The name in field 2 can contain whitespace and closing parentheses.
    let (_, rest) = stat.rsplit_once(')').ok_or_else(invalid)?;
    let mut fields = rest.split_whitespace();
    let state = fields.next().ok_or_else(invalid)?;
    let start_ticks = fields
        .nth(18) // starttime, field 22 of proc_pid_stat(5)
        .and_then(|field| field.parse().ok())
        .ok_or_else(invalid)?;
    Ok(Observation {
        running: !matches!(state, "Z" | "X" | "x"),
        start_ticks,
    })
}

#[cfg(test)]
mod tests {
    use super::{Process, ProcessView, Processes, observe, parse_stat};

    #[test]
    fn stat_uses_the_last_parenthesis_and_treats_zombies_as_exited() {
        let stat = format!("42 (x) y) Z {} 123 9", "0 ".repeat(18));
        let observed = parse_stat(&stat).unwrap();
        assert_eq!(observed.start_ticks, 123);
        assert!(!observed.running);
    }

    #[test]
    fn a_recycled_pid_does_not_block_deletion() {
        let pid = std::process::id();
        let current = observe(pid).unwrap().unwrap();
        let processes = Processes {
            host: ProcessView::current().unwrap(),
            processes: vec![Process {
                pid,
                start_ticks: current.start_ticks + 1,
            }],
        };
        assert!(processes.running().unwrap().is_empty());
    }

    #[test]
    fn records_from_a_different_pid_namespace_are_not_treated_as_exited() {
        let mut previous = ProcessView::current().unwrap();
        previous.namespace.push_str("-different");
        let processes = Processes {
            host: previous,
            processes: vec![Process {
                pid: 1,
                start_ticks: 1,
            }],
        };
        assert!(processes.running().is_err());
    }
}
