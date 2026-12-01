//! Bounded directory traversal and candidate assembly.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use regex::Regex;

use super::entry::{Candidate, is_collection, normalized_stem, title_for};
use super::inspect::rpg_entry;
use gamemanager_config::{MAX_DEPTH, ScanOptions};
use gamemanager_core::{
    LaunchTarget, NwjsEntry, RunnerKind, invalid, is_native, is_windows, package_manifest,
};

const ENTRY_BUDGET: usize = 20_000;

/// Finds candidate games without executing files or changing library state.
///
/// # Errors
///
/// Returns an error for invalid options, unreadable directories, or an exhausted
/// entry budget. Child symlinks are not followed; configured depth truncates
/// traversal intentionally rather than presenting a safety-limit failure.
pub fn scan(root: &Path, options: &ScanOptions) -> io::Result<Vec<Candidate>> {
    if options.depth > MAX_DEPTH || options.exclude.len() > 64 {
        return Err(invalid("scan depth must be 0–16 and exclusions at most 64"));
    }
    let filters = options
        .exclude
        .iter()
        .map(|pattern| {
            if pattern.trim().is_empty() || pattern.len() > 512 {
                return Err(invalid("exclusion expressions must contain 1–512 bytes"));
            }
            Regex::new(pattern).map_err(io::Error::other)
        })
        .collect::<io::Result<Vec<_>>>()?;
    let root = fs::canonicalize(root)?;
    if !root.is_dir() {
        return Err(invalid("scan root must be a directory"));
    }
    let mut scanner = Scanner {
        root: &root,
        options,
        filters,
        remaining: ENTRY_BUDGET,
        found: Vec::new(),
    };
    scanner.walk(&root, 0)?;
    scanner.found.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then(a.root.cmp(&b.root))
    });
    Ok(scanner.found)
}

struct Scanner<'scan> {
    root: &'scan Path,
    options: &'scan ScanOptions,
    filters: Vec<Regex>,
    remaining: usize,
    found: Vec<Candidate>,
}

impl Scanner<'_> {
    fn walk(&mut self, dir: &Path, depth: usize) -> io::Result<()> {
        let mut files = Vec::new();
        let mut directories = Vec::new();
        for entry in fs::read_dir(dir)? {
            if self.remaining == 0 {
                return Err(invalid(
                    "scan exceeded 20,000 entries; choose a narrower folder",
                ));
            }
            self.remaining -= 1;
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            let mut relative = path
                .strip_prefix(self.root)
                .expect("directory entries remain below the scan root")
                .to_string_lossy()
                .into_owned();
            if kind.is_dir() {
                relative.push('/');
            }
            if self.filters.iter().any(|filter| filter.is_match(&relative)) {
                continue;
            }
            if kind.is_dir() {
                directories.push(path);
            } else if kind.is_file() {
                files.push(path);
            }
        }
        files.sort();
        directories.sort();
        let mut targets = Vec::new();
        let package = files
            .iter()
            .any(|p| p.file_name().is_some_and(|n| n == "package.json"))
            && package_manifest(dir).is_ok();
        if package {
            targets.push(LaunchTarget::Nwjs {
                entry: NwjsEntry::Package {
                    root: dir.to_path_buf(),
                },
            });
        } else if let Some(html) = rpg_entry(dir) {
            targets.push(LaunchTarget::Nwjs {
                entry: NwjsEntry::Html { document: html },
            });
        }
        for path in files {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            if name.ends_with(".dll") || name.contains(".so") || name == "nw" || name == "node" {
                continue;
            }
            let inspected = if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
            {
                is_windows(&path).map(|yes| {
                    yes.then_some(LaunchTarget::Umu {
                        program: path.clone(),
                    })
                })
            } else {
                is_native(&path).map(|yes| {
                    yes.then_some(LaunchTarget::Native {
                        program: path.clone(),
                    })
                })
            };
            match inspected {
                Ok(Some(target)) => targets.push(target),
                Ok(None) => {}
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied
                    ) => {}
                Err(error) => return Err(error),
            }
        }
        targets.retain(|target| {
            let relative = target
                .path()
                .strip_prefix(self.root)
                .expect("scanner targets remain below the selected root")
                .to_string_lossy();
            !self.filters.iter().any(|filter| filter.is_match(&relative))
        });
        let dirname = title_for(dir);
        let strong = targets
            .iter()
            .any(|target| target.kind() == RunnerKind::Nwjs)
            || targets
                .iter()
                .any(|target| normalized_stem(target.path()) == normalized_stem(dir));
        if !targets.is_empty() {
            if strong || (depth > 0 && !is_collection(&dirname)) {
                self.push(dirname, dir, targets);
            } else {
                let mut groups: BTreeMap<String, Vec<LaunchTarget>> = BTreeMap::new();
                for target in targets {
                    groups
                        .entry(normalized_stem(target.path()))
                        .or_default()
                        .push(target);
                }
                for entries in groups.into_values() {
                    self.push(title_for(entries[0].path()), dir, entries);
                }
            }
        }
        if !strong && depth < self.options.depth {
            for directory in directories {
                self.walk(&directory, depth + 1)?;
            }
        }
        Ok(())
    }

    fn push(&mut self, title: String, root: &Path, mut entries: Vec<LaunchTarget>) {
        entries.sort_by_key(|entry| {
            let rank = if entry.kind() == self.options.preferred {
                0
            } else {
                match entry.kind() {
                    RunnerKind::Native => 1,
                    RunnerKind::Nwjs => 2,
                    _ => 3,
                }
            };
            (rank, entry.path().to_path_buf())
        });
        self.found.push(Candidate {
            title,
            root: root.to_path_buf(),
            entries,
        });
    }
}
