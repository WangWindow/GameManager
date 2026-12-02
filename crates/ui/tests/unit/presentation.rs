//! Private presentation checks kept inside the crate without widening visibility.

use crate::forms::{EntryPick, argument_lines, path_field};
use crate::library::columns;
use crate::settings::format_profile_size;
use crate::shell::{ProfilesState, import_paths_summary};
use gamemanager_api::{ApiError, Event, ProfileSummary};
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
