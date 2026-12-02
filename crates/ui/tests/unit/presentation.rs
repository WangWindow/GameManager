//! Private presentation checks kept inside the crate without widening visibility.

use crate::forms::{EntryPick, argument_lines, path_field};
use crate::library::columns;
use crate::scan::{
    add_exclusion, all_selectable_selected, remove_exclusion, reset_exclusions, scan_summary,
    selectable_count,
};
use crate::settings::format_profile_size;
use crate::shell::{ProfilesState, import_paths_summary};
use gamemanager_api::{
    ApiError, Event, MAX_EXCLUSIONS, ProfileSummary, ScanCandidate, ScanOptions,
};
use std::path::PathBuf;

#[test]
fn argument_form_preserves_empty_arguments_and_whitespace() {
    let arguments = ["", "two words", "  spaced  ", ""];
    assert_eq!(argument_lines(&arguments.join("\n")), arguments);
    assert!(argument_lines("").is_empty());
}

#[test]
fn grid_adapts_to_available_width_and_density() {
    assert_eq!(columns(520.0, false), 3);
    assert_eq!(columns(900.0, false), 5);
    assert_eq!(columns(1400.0, false), 7);
    assert!(columns(900.0, true) > columns(900.0, false));
}

#[test]
fn path_fields_trim_and_reject_blank_values() {
    assert_eq!(path_field(""), None);
    assert_eq!(path_field("   "), None);
    assert_eq!(
        path_field(" /games/Example "),
        Some(PathBuf::from("/games/Example"))
    );
}

#[test]
fn grid_never_produces_a_single_or_unbounded_column() {
    assert_eq!(columns(320.0, false), 2);
    assert_eq!(columns(1240.0, false), 7);
    assert!(columns(700.0, true) >= columns(700.0, false));
}

#[test]
fn entry_pickers_request_one_mode_at_a_time() {
    let file = EntryPick::File.prompt();
    assert!(file.files);
    assert!(!file.directories);
    assert!(!file.multiple);

    let folder = EntryPick::Folder.prompt();
    assert!(!folder.files);
    assert!(folder.directories);
    assert!(!folder.multiple);
}

#[test]
fn dropped_path_summary_names_every_outcome() {
    assert_eq!(
        import_paths_summary(2, 1, 3),
        "Imported 2 games · 1 already in your library · 3 skipped"
    );
    assert_eq!(import_paths_summary(1, 0, 0), "Imported 1 game");
    assert_eq!(
        import_paths_summary(0, 3, 2),
        "No new games added · 3 already in your library · 2 skipped. \
         Use Scan for a folder of games."
    );
    assert_eq!(
        import_paths_summary(0, 0, 4),
        "No new games added · 4 skipped. Use Scan for a folder of games."
    );
    assert_eq!(import_paths_summary(0, 0, 0), "No new games added");
}

fn profile(id: u64, title: Option<&str>) -> ProfileSummary {
    ProfileSummary {
        id,
        directory: PathBuf::from(format!("/profiles/{id}")),
        game_title: title.map(str::to_owned),
        bytes: Some(1024),
        exists: true,
    }
}

#[test]
fn newer_profile_listing_wins_over_a_stale_response() {
    let mut state = ProfilesState::default();
    let first = state.begin();
    let second = state.begin();

    assert!(!state.finish(first, Ok(Event::ProfilesListed(vec![profile(1, None)]))));
    assert!(state.pending);

    assert!(state.finish(
        second,
        Ok(Event::ProfilesListed(vec![profile(2, Some("Example"))]))
    ));
    assert!(!state.pending);
    assert!(state.loaded);
    assert_eq!(state.items.len(), 1);
    assert_eq!(state.items[0].id, 2);
}

#[test]
fn profile_errors_keep_the_last_successful_listing() {
    let mut state = ProfilesState::default();
    let generation = state.begin();
    assert!(state.finish(
        generation,
        Ok(Event::ProfilesListed(vec![profile(7, None)]))
    ));
    let generation = state.begin();
    assert!(state.finish(generation, Err(ApiError::new("profile folder unreadable"))));
    assert!(!state.pending);
    assert!(state.loaded);
    assert_eq!(state.items[0].id, 7);
    assert_eq!(state.error.as_deref(), Some("profile folder unreadable"));
}

#[test]
fn profile_sizes_are_compact_and_explicit_about_missing_data() {
    assert_eq!(format_profile_size(None), "Size unavailable");
    assert_eq!(format_profile_size(Some(0)), "0 B");
    assert_eq!(format_profile_size(Some(1023)), "1023 B");
    assert_eq!(format_profile_size(Some(1024)), "1.0 KB");
    assert_eq!(format_profile_size(Some(1536)), "1.5 KB");
    assert_eq!(format_profile_size(Some(10 * 1024)), "10 KB");
    assert_eq!(format_profile_size(Some(5 * 1024 * 1024 * 1024)), "5.0 GB");
}

#[test]
fn exclusion_rules_trim_and_reject_blank_duplicate_or_invalid_input() {
    let mut rules = vec!["(^|/)node_modules(/|$)".to_owned()];

    assert_eq!(
        add_exclusion(&mut rules, "   ").unwrap_err(),
        "Enter a rule first."
    );
    assert_eq!(
        add_exclusion(&mut rules, " (^|/)node_modules(/|$) ").unwrap_err(),
        "That rule is already in the list."
    );
    assert_eq!(
        add_exclusion(&mut rules, "[").unwrap_err(),
        "Enter a valid regular expression."
    );
    assert!(add_exclusion(&mut rules, "  target/debug  ").is_ok());
    assert_eq!(rules, ["(^|/)node_modules(/|$)", "target/debug"]);
}

#[test]
fn exclusion_rules_stop_at_the_limit_and_remove_in_place() {
    let mut rules = vec!["first".to_owned(), "second".to_owned(), "third".to_owned()];
    remove_exclusion(&mut rules, 1);
    assert_eq!(rules, ["first", "third"]);
    remove_exclusion(&mut rules, 9);
    assert_eq!(rules, ["first", "third"]);

    let mut full: Vec<String> = (0..MAX_EXCLUSIONS)
        .map(|index| format!("rule-{index}"))
        .collect();
    assert_eq!(
        add_exclusion(&mut full, "one-too-many").unwrap_err(),
        format!("The list is full ({MAX_EXCLUSIONS} rules).")
    );
    assert_eq!(full.len(), MAX_EXCLUSIONS);
}

#[test]
fn exclusion_rules_reset_to_the_built_in_list() {
    let mut rules = vec!["custom".to_owned()];
    reset_exclusions(&mut rules);
    assert_eq!(rules, ScanOptions::default().exclude);
    assert!(!rules.is_empty());
}

fn scan_candidate(duplicate: bool) -> ScanCandidate {
    ScanCandidate {
        title: if duplicate { "Existing" } else { "New" }.into(),
        root: PathBuf::from("/games/Example"),
        entries: Vec::new(),
        duplicate,
    }
}

#[test]
fn scan_summary_counts_found_selected_and_already_imported() {
    let candidates = [
        scan_candidate(false),
        scan_candidate(true),
        scan_candidate(false),
    ];

    assert_eq!(
        scan_summary(&candidates, &[true, true, false]),
        "3 found · 1 selected · 1 already imported"
    );
    assert_eq!(
        scan_summary(&candidates, &[true, false, true]),
        "3 found · 2 selected · 1 already imported"
    );
    assert_eq!(
        scan_summary(&candidates, &[]),
        "3 found · 0 selected · 1 already imported"
    );

    let clean = [scan_candidate(false), scan_candidate(false)];
    assert_eq!(scan_summary(&clean, &[true, true]), "2 found · 2 selected");
    assert_eq!(scan_summary(&[], &[]), "0 found · 0 selected");
}

#[test]
fn select_all_counts_only_eligible_candidates() {
    let candidates = [
        scan_candidate(false),
        scan_candidate(true),
        scan_candidate(false),
    ];
    assert_eq!(selectable_count(&candidates), 2);
    assert!(!all_selectable_selected(&candidates, &[true, false, false]));
    assert!(all_selectable_selected(&candidates, &[true, false, true]));
    assert!(!all_selectable_selected(&candidates, &[]));

    let imported = [scan_candidate(true)];
    assert_eq!(selectable_count(&imported), 0);
    assert!(!all_selectable_selected(&imported, &[true]));
}
