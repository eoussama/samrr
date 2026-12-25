//! Choosing the text a player reads.

use samrr_keyvalues::{Section, Value};

/// The language a text falls back to when it is not in the one asked for.
const FALLBACK_LANGUAGE: &str = "english";

/// The text `display` holds under `key`, in `language`.
///
/// A text is given either once for every language, or in a section that has it by language.
/// One that is missing in `language` is taken in English, and `None` is left when neither has
/// it. A text such as `#ACH_NAME` is the name of one that was never filled in, and counts as
/// missing.
pub(crate) fn localized(display: Option<&Section>, key: &str, language: &str) -> Option<String> {
    let text = match display?.get(key)? {
        Value::Section(languages) => [language, FALLBACK_LANGUAGE]
            .iter()
            .filter_map(|language| languages.get(language))
            .filter_map(Value::to_text)
            .find(|text| is_written(text)),
        scalar => scalar.to_text(),
    };

    text.filter(|text| is_written(text))
}

/// Whether a text is one a player can read, rather than empty or the name of a missing one.
fn is_written(text: &str) -> bool {
    // Such a name is one word with letters in it, unlike `#1` or `#1 Fan`.
    let is_name = text.starts_with('#')
        && text.contains(char::is_alphabetic)
        && !text.contains(char::is_whitespace);

    !text.trim().is_empty() && !is_name
}
