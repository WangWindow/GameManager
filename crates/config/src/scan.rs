//! Built-in scan scheme loaded from `scan.toml`.

use std::sync::OnceLock;

use gamemanager_core::RunnerKind;
use serde::Deserialize;

/// Maximum user-selected depth below the scan root.
pub const MAX_DEPTH: usize = 16;
/// Maximum number of exclusion expressions kept in one scan scheme.
pub const MAX_EXCLUSIONS: usize = 64;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scheme {
    depth: usize,
    exclude: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    default: Scheme,
}

static BUILTIN: OnceLock<Rules> = OnceLock::new();

fn builtin() -> &'static Rules {
    BUILTIN.get_or_init(|| {
        toml::from_str(include_str!("../scan.toml")).expect("the shipped scan.toml must be valid")
    })
}

/// Discovery limits and candidate preference; never a launch fallback policy.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScanOptions {
    /// Root is level zero. Reaching this depth stops descent normally.
    pub depth: usize,
    /// Regular expressions matched against relative paths, with `/` for folders.
    pub exclude: Vec<String>,
    /// Ranks alternatives only; never changes the runner of an imported game.
    pub preferred: RunnerKind,
}

impl Default for ScanOptions {
    fn default() -> Self {
        let scheme = &builtin().default;
        Self {
            depth: scheme.depth.min(MAX_DEPTH),
            exclude: scheme.exclude.clone(),
            preferred: RunnerKind::Native,
        }
    }
}

impl ScanOptions {
    /// Validates one exclusion expression before it is stored or compiled.
    ///
    /// # Errors
    ///
    /// Returns an error for blank or oversized input, or invalid regex syntax.
    pub fn validate_exclusion(pattern: &str) -> std::io::Result<()> {
        if pattern.trim().is_empty() || pattern.len() > 512 {
            return Err(gamemanager_core::invalid(
                "exclusion expressions must contain 1–512 bytes",
            ));
        }
        regex::Regex::new(pattern).map(|_| ()).map_err(|error| {
            gamemanager_core::invalid(&format!("invalid exclusion expression: {error}"))
        })
    }

    /// Validates bounds before path traversal starts.
    ///
    /// # Errors
    ///
    /// Returns an error for an out-of-range depth or too many expressions.
    pub fn validate(&self) -> std::io::Result<()> {
        if self.depth > MAX_DEPTH || self.exclude.len() > MAX_EXCLUSIONS {
            return Err(gamemanager_core::invalid(
                "scan depth must be 0–16 and exclusions at most 64",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rules_come_from_the_shipped_file() {
        let options = ScanOptions::default();
        assert_eq!(options.depth, 4);
        assert!(!options.exclude.is_empty());
        assert!(
            options
                .exclude
                .iter()
                .all(|pattern| regex::Regex::new(pattern).is_ok())
        );
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;

    #[test]
    fn validation_accepts_the_documented_bounds_and_rejects_outside_values() {
        let mut options = ScanOptions {
            depth: MAX_DEPTH,
            exclude: (0..MAX_EXCLUSIONS)
                .map(|index| format!("exclude-{index}"))
                .collect(),
            ..ScanOptions::default()
        };
        assert!(options.validate().is_ok());

        options.depth = MAX_DEPTH + 1;
        assert!(options.validate().is_err());

        options.depth = 0;
        options.exclude.push("one-too-many".into());
        assert!(options.validate().is_err());
    }

    #[test]
    fn exclusions_are_validated_as_bounded_regular_expressions() {
        assert!(ScanOptions::validate_exclusion("(?i)(^|/)node_modules(/|$)").is_ok());
        assert!(ScanOptions::validate_exclusion("   ").is_err());
        assert!(ScanOptions::validate_exclusion(&"a".repeat(513)).is_err());
        let error = ScanOptions::validate_exclusion("[").unwrap_err();
        assert!(error.to_string().contains("invalid exclusion"));
    }
}
