//! Scan dialog: choose a folder, review candidates, and import selected entries.

use std::path::PathBuf;

use cpui::{FileDialog, Ui};

use gamemanager_api::{
    MAX_DEPTH, MAX_EXCLUSIONS, Message, RunnerKind, ScanCandidate, ScanOptions, ScanRequest,
    ScanSelection,
};

use crate::app::GameManager;
use crate::jobs::MessageJob;
use crate::locale::{self, Tr};

/// One scan session, kept while the dialog is open.
pub(crate) struct ScanState {
    pub(crate) directory_text: String,
    pub(crate) depth: usize,
    pub(crate) exclusions: String,
    pub(crate) preferred: RunnerKind,
    pub(crate) candidates: Vec<ScanCandidate>,
    pub(crate) selected: Vec<bool>,
    pub(crate) entry: Vec<usize>,
    pub(crate) scanned: bool,
    pub(crate) scanning: bool,
    pub(crate) error: Option<String>,
}

impl ScanState {
    pub(crate) fn new(options: ScanOptions) -> Self {
        Self {
            directory_text: String::new(),
            depth: options.depth,
            exclusions: options.exclude.join("\n"),
            preferred: options.preferred,
            candidates: Vec::new(),
            selected: Vec::new(),
            entry: Vec::new(),
            scanned: false,
            scanning: false,
            error: None,
        }
    }

    fn options(&self) -> Result<ScanOptions, String> {
        let mut exclude = Vec::new();
        for line in self.exclusions.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            ScanOptions::validate_exclusion(line).map_err(|error| error.to_string())?;
            exclude.push(line.to_owned());
        }
        if self.depth > MAX_DEPTH || exclude.len() > MAX_EXCLUSIONS {
            return Err(cpui::t!("scan-validation-bounds").to_string());
        }
        Ok(ScanOptions {
            depth: self.depth,
            exclude,
            preferred: self.preferred,
        })
    }

    fn selected_count(&self) -> usize {
        self.candidates
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !candidate.duplicate && self.selected.get(*index).copied().unwrap_or(false)
            })
            .count()
    }

    fn selections(&self) -> Vec<ScanSelection> {
        self.candidates
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !candidate.duplicate && self.selected.get(*index).copied().unwrap_or(false)
            })
            .map(|(index, candidate)| ScanSelection {
                candidate: candidate.clone(),
                entry: self.entry.get(index).copied().unwrap_or(0),
            })
            .collect()
    }
}

/// Draws the scan dialog and applies its file-picker result.
pub(crate) fn scan_dialog(app: &mut GameManager, ui: &mut Ui<'_>) {
    let Some(mut scan) = app.scan.take() else {
        return;
    };
    if !ui.is_dialog_open("scan") {
        app.scan = None;
        return;
    }

    if let Some(paths) = ui.file_dialog_result("scan-folder")
        && let Some(path) = paths.first()
    {
        scan.directory_text = path.to_string_lossy().into_owned();
    }

    let busy = app.busy.is_some();
    let mut browse = false;
    let mut start = false;
    let mut import = false;
    let mut close = false;

    ui.dialog("scan")
        .title(cpui::t!("scan-title"))
        .children(|ui| {
            ui.row().w_fill().gap(6).children(|ui| {
                ui.text_input(&mut scan.directory_text)
                    .placeholder(cpui::t!("placeholder-scan-path"))
                    .w_fill()
                    .disabled(busy || scan.scanning);
                if ui
                    .button(cpui::t!("action-browse"))
                    .small()
                    .disabled(busy || scan.scanning)
                    .clicked()
                {
                    browse = true;
                }
            });
            ui.row().w_fill().items_center().gap(6).children(|ui| {
                ui.text(cpui::t!("label-depth")).w_fill();
                if ui
                    .button("−")
                    .small()
                    .outline()
                    .disabled(scan.depth == 0 || busy)
                    .clicked()
                {
                    scan.depth = scan.depth.saturating_sub(1);
                }
                ui.text(scan.depth);
                if ui
                    .button("+")
                    .small()
                    .outline()
                    .disabled(scan.depth >= MAX_DEPTH || busy)
                    .clicked()
                {
                    scan.depth += 1;
                }
                ui.select(&mut scan.preferred, &RUNNERS)
                    .w(120)
                    .disabled(busy || scan.scanning);
            });
            ui.text_input(&mut scan.exclusions)
                .placeholder(cpui::t!("placeholder-exclusions"))
                .multiline(3)
                .w_fill()
                .disabled(busy);
            if let Some(message) = &scan.error {
                ui.alert(message).danger();
            }
            if scan.scanning {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.spinner();
                    ui.text(cpui::t!("scan-scanning")).muted();
                });
            } else if scan.scanned {
                let eligible = scan.selected_count();
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(cpui::t!("scan-selected", count = eligible))
                        .muted()
                        .w_fill();
                    if ui
                        .button(cpui::t!("action-import-count", count = eligible))
                        .primary()
                        .small()
                        .disabled(eligible == 0 || busy)
                        .clicked()
                    {
                        import = true;
                    }
                });
                let mut selected = scan.selected.clone();
                let mut entries = scan.entry.clone();
                ui.list(scan.candidates.len())
                    .row_height(34)
                    .h(260)
                    .show(|ui, index| {
                        let candidate = &scan.candidates[index];
                        let mut checked = selected.get(index).copied().unwrap_or(false);
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            if ui
                                .checkbox(&mut checked, &candidate.title)
                                .disabled(candidate.duplicate || busy || scan.scanning)
                                .changed()
                            {
                                selected[index] = checked;
                            }
                            if candidate.duplicate {
                                ui.badge(cpui::t!("badge-already-imported"));
                            } else {
                                let mut chosen = entries.get(index).copied().unwrap_or_default();
                                let options: Vec<(usize, String)> = candidate
                                    .entries
                                    .iter()
                                    .enumerate()
                                    .map(|(entry_index, entry)| {
                                        (
                                            entry_index,
                                            format!(
                                                "{} · {}",
                                                locale::runner(entry.runner),
                                                entry.path.display()
                                            ),
                                        )
                                    })
                                    .collect();
                                ui.select(&mut chosen, &options).small().w_fill();
                                entries[index] = chosen;
                            }
                        });
                    });
                scan.selected = selected;
                scan.entry = entries;
            }
            ui.row().w_fill().justify_end().gap(8).children(|ui| {
                if ui
                    .button(cpui::t!("action-close"))
                    .outline()
                    .disabled(busy)
                    .clicked()
                {
                    close = true;
                }
                if ui
                    .button(cpui::t!("action-scan"))
                    .primary()
                    .disabled(busy || scan.scanning || scan.directory_text.trim().is_empty())
                    .clicked()
                {
                    start = true;
                }
            });
        });

    if browse {
        ui.show_file_dialog(
            "scan-folder",
            FileDialog::open_folder().title(cpui::t!("dialog-choose-games-folder").to_string()),
        );
    }
    if start {
        match scan.options() {
            Ok(options) => {
                let directory = PathBuf::from(scan.directory_text.trim());
                scan.error = None;
                scan.scanning = true;
                scan.scanned = false;
                scan.candidates.clear();
                scan.selected.clear();
                scan.entry.clear();
                app.scan = Some(scan);
                app.dispatch_message(
                    Message::Scan(ScanRequest { directory, options }),
                    MessageJob::Scan,
                    cpui::t!("scan-scanning"),
                );
                return;
            }
            Err(message) => scan.error = Some(message),
        }
    }
    if import {
        let selections = scan.selections();
        app.scan = Some(scan);
        app.dispatch_message(
            Message::Import(selections),
            MessageJob::Import,
            cpui::t!("busy-importing-selected"),
        );
        return;
    }
    if close {
        ui.close_dialog("scan");
        app.scan = None;
    } else if ui.is_dialog_open("scan") {
        app.scan = Some(scan);
    } else {
        app.scan = None;
    }
}

const RUNNERS: [(RunnerKind, Tr); 3] = [
    (RunnerKind::Native, Tr("runner-native")),
    (RunnerKind::Nwjs, Tr("runner-nwjs")),
    (RunnerKind::Umu, Tr("runner-umu")),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(duplicate: bool) -> ScanCandidate {
        ScanCandidate {
            title: "Example".into(),
            root: "/games/Example".into(),
            entries: vec![],
            duplicate,
        }
    }

    #[test]
    fn scan_options_reject_invalid_rules_and_bound_depth() {
        let mut scan = ScanState::new(ScanOptions::default());
        scan.exclusions = "[".into();
        assert!(scan.options().is_err());
        scan.exclusions = String::new();
        scan.depth = MAX_DEPTH + 1;
        assert!(scan.options().is_err());
        scan.depth = 2;
        assert!(scan.options().is_ok());
    }

    #[test]
    fn a_nonzero_entry_choice_is_preserved_for_import() {
        let mut scan = ScanState::new(ScanOptions::default());
        let mut first = candidate(false);
        first.entries = vec![
            gamemanager_api::ScanEntry {
                runner: RunnerKind::Native,
                path: "/games/Example/a.sh".into(),
                target: gamemanager_api::LaunchTarget::Native {
                    program: "/games/Example/a.sh".into(),
                },
            },
            gamemanager_api::ScanEntry {
                runner: RunnerKind::Umu,
                path: "/games/Example/b.exe".into(),
                target: gamemanager_api::LaunchTarget::Umu {
                    program: "/games/Example/b.exe".into(),
                },
            },
        ];
        scan.candidates = vec![first];
        scan.selected = vec![true];
        scan.entry = vec![1];
        assert_eq!(scan.selections()[0].entry, 1);
    }

    #[test]
    fn selections_skip_duplicates_and_unselected_rows() {
        let mut scan = ScanState::new(ScanOptions::default());
        scan.candidates = vec![candidate(false), candidate(true), candidate(false)];
        scan.selected = vec![true, true, false];
        scan.entry = vec![0, 0, 0];
        assert_eq!(scan.selected_count(), 1);
        assert_eq!(scan.selections().len(), 1);
        assert_eq!(scan.selections()[0].candidate.title, "Example");
    }
}
