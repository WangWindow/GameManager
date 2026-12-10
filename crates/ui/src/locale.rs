//! Interface translations and the persisted language choice.
//!
//! CPUI installs one Fluent catalog for the process; every window reads it when
//! it draws, so switching the language updates the running interface without a
//! restart. English is the source language and the fallback for missing text.

use std::fmt;

use cpui::Locale;
use cpui::i18n::{Message, Translations};
use gamemanager_api::{Language, RunnerKind};

/// The application's own text for every shipped language.
pub(crate) fn translations() -> Translations {
    Translations::new()
        .add("en-US", include_str!("../locales/en-US.ftl"))
        .add("zh-CN", include_str!("../locales/zh-CN.ftl"))
}

/// Installs the catalog, applies the persisted choice, and returns the
/// framework's text for the resulting language.
pub(crate) fn install(language: Language) -> Locale {
    translations().install();
    if let Some(tag) = explicit_tag(language) {
        cpui::i18n::set_language(tag);
    }
    framework_locale()
}

/// The framework's text matching the language the catalog settled on.
pub(crate) fn framework_locale() -> Locale {
    cpui::i18n::language()
        .as_deref()
        .and_then(Locale::for_language)
        .unwrap_or_default()
}

/// The installed language tag for a preference, resolving the system language.
pub(crate) fn tag(language: Language) -> &'static str {
    match language {
        Language::System => {
            let chinese = cpui::preferred_languages().iter().any(|tag| {
                tag.split(['-', '_'])
                    .next()
                    .is_some_and(|language| language.eq_ignore_ascii_case("zh"))
            });
            if chinese { "zh-CN" } else { "en-US" }
        }
        Language::English => "en-US",
        Language::Chinese => "zh-CN",
    }
}

fn explicit_tag(language: Language) -> Option<&'static str> {
    match language {
        Language::System => None,
        language => Some(tag(language)),
    }
}

/// A message id that can live in a constant and display in the current
/// language, for select and segmented options.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tr(pub(crate) &'static str);

impl fmt::Display for Tr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&Message::new(self.0), f)
    }
}

/// The translated name of a runner.
pub(crate) const fn runner(runner: RunnerKind) -> Tr {
    Tr(match runner {
        RunnerKind::Native => "runner-native",
        RunnerKind::Nwjs => "runner-nwjs",
        RunnerKind::Umu => "runner-umu",
        RunnerKind::External => "runner-external",
    })
}

/// Installs English for tests that assert visible labels, whichever language
/// the machine prefers.
#[cfg(test)]
pub(crate) fn use_english() {
    use std::sync::Once;

    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        translations().install();
        cpui::i18n::set_language("en-US");
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_have_the_same_messages_and_variables() {
        assert_eq!(translations().check(), Vec::<String>::new());
    }

    #[test]
    fn messages_render_arguments_and_plurals() {
        use_english();
        assert_eq!(cpui::t!("status-games", count = 1).to_string(), "1 game");
        assert_eq!(cpui::t!("status-games", count = 3).to_string(), "3 games");
        assert_eq!(
            cpui::t!("action-play-game", title = "Example").to_string(),
            "Play Example"
        );
    }

    #[test]
    fn explicit_language_choices_resolve_to_their_tags() {
        assert_eq!(tag(Language::English), "en-US");
        assert_eq!(tag(Language::Chinese), "zh-CN");
    }
}
