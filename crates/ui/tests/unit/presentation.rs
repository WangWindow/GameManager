//! Private presentation checks kept inside the crate without widening visibility.

use crate::forms::{EntryPick, argument_lines, path_field};
use crate::library::columns;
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

    let folder = EntryPick::PackageDirectory.prompt();
    assert!(!folder.files);
    assert!(folder.directories);
    assert!(!folder.multiple);
}
