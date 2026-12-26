//! What is said.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

use super::Language;

/// A sign that is not seen, and says that what comes after it runs from right to left.
pub(super) const FROM_THE_RIGHT: char = '\u{200F}';

/// The signs around what may run the other way than what it stands in. They are not seen either.
pub(super) const SET_APART: char = '\u{2068}';
pub(super) const SET_APART_UNTIL: char = '\u{2069}';

/// The texts of a language, by their names.
type Texts = HashMap<&'static str, &'static str>;

thread_local! {
    /// The language the window speaks.
    static SPOKEN: Cell<Language> = const { Cell::new(Language::English) };
}

/// Speak a language from here on.
pub(crate) fn speak(language: Language) {
    SPOKEN.set(language);
}

/// The language that is spoken.
pub(crate) fn spoken_language() -> Language {
    SPOKEN.get()
}

/// The file with everything that is said in a language.
fn file_of(language: Language) -> &'static str {
    match language {
        Language::English => include_str!("../../texts/en.txt"),
        Language::Arabic => include_str!("../../texts/ar.txt"),
        Language::German => include_str!("../../texts/de.txt"),
        Language::Spanish => include_str!("../../texts/es.txt"),
        Language::French => include_str!("../../texts/fr.txt"),
        Language::Italian => include_str!("../../texts/it.txt"),
        Language::Japanese => include_str!("../../texts/ja.txt"),
        Language::Korean => include_str!("../../texts/ko.txt"),
        Language::SimplifiedChinese => include_str!("../../texts/zh-Hans.txt"),
        Language::TraditionalChinese => include_str!("../../texts/zh-Hant.txt"),
    }
}

/// The texts of a language, which are read the first time one is asked for.
fn texts_of(language: Language) -> &'static Texts {
    static TEXTS: [OnceLock<Texts>; Language::ALL.len()] =
        [const { OnceLock::new() }; Language::ALL.len()];

    TEXTS[language as usize].get_or_init(|| read(file_of(language)))
}

/// Read a file of texts. A line that begins with a number sign is for whoever translates it.
fn read(file: &'static str) -> Texts {
    file.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once(" = "))
        .collect()
}

/// The text of a name, in the language that is spoken. The tests see to it that there is one of
/// each name; without it, the name itself is better than nothing.
pub(crate) fn say(name: &'static str) -> &'static str {
    texts_of(spoken_language()).get(name).unwrap_or(&name)
}

/// The text of a name with what stands in braces filled in.
pub(crate) fn say_with(name: &'static str, values: &[(&str, &dyn Display)]) -> String {
    fill(say(name), values)
}

/// The text about a number of things, with the number and more filled in.
pub(crate) fn say_number(name: &str, number: usize, values: &[(&str, &dyn Display)]) -> String {
    let language = spoken_language();
    let texts = texts_of(language);
    let way = language.way_to_count(number);
    let text = texts
        .get(format!("{name}.{way}").as_str())
        .copied()
        .unwrap_or_default();

    fill(&fill(text, &[("number", &number)]), values)
}

/// Several things in one line, with between any two of them what the text `name` has there.
pub(crate) fn say_list<T: AsRef<str>>(
    name: &'static str,
    things: impl IntoIterator<Item = T>,
) -> String {
    let between = say_with(name, &[("one", &""), ("other", &"")]);
    let things: Vec<_> = things
        .into_iter()
        .map(|thing| set_apart(thing.as_ref()))
        .collect();

    things.join(&between)
}

/// Among words from right to left, a name may run the other way. It is set apart, so that it does
/// not change the order of what is around it. A number does not, and is better left alone, as is
/// what has names in it that are set apart already.
fn set_apart(value: &str) -> String {
    if spoken_language().is_from_the_right()
        && has_letters_from_the_left(value)
        && !value.contains(SET_APART)
    {
        format!("{SET_APART}{value}{SET_APART_UNTIL}")
    } else {
        value.to_owned()
    }
}

/// Whether a text has a letter that is read from left to right.
pub(super) fn has_letters_from_the_left(text: &str) -> bool {
    // Hebrew and Arabic, with all that was added to them later.
    let from_the_right = |letter| matches!(letter, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FEFC}');

    text.chars()
        .any(|letter| letter.is_alphabetic() && !from_the_right(letter))
}

/// Fill in what stands in braces.
fn fill(text: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;

    while let Some((before, after)) = rest.split_once('{') {
        filled += before;

        let Some((name, after)) = after.split_once('}') else {
            rest = after;
            break;
        };

        match values.iter().find(|(it, _)| *it == name) {
            Some((_, value)) => filled += &set_apart(&value.to_string()),
            None => filled.extend(["{", name, "}"]),
        }

        rest = after;
    }

    filled += rest;

    // A line that begins with a number has to be told which way it runs, or the number is lost.
    let begins_with_a_number = filled.starts_with(|letter: char| letter.is_ascii_digit());
    if begins_with_a_number && spoken_language().is_from_the_right() {
        filled.insert(0, FROM_THE_RIGHT);
    }

    filled
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::*;

    /// The name of a text without the way it counts, when it counts.
    fn stem(name: &str) -> &str {
        ["one", "two", "few", "many", "other"]
            .iter()
            .find_map(|way| name.strip_suffix(way)?.strip_suffix('.'))
            .unwrap_or(name)
    }

    /// What stands in braces in a text.
    fn places(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|part| Some(part.split_once('}')?.0))
            .collect()
    }

    /// Every file with code of the window, but this one.
    fn code() -> String {
        let mut folders = vec![PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/src"))];
        let mut code = String::new();

        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();

                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with(Path::new("language/texts.rs")) {
                    code += &fs::read_to_string(path).unwrap();
                }
            }
        }

        code
    }

    #[test]
    fn every_language_says_everything() {
        let english = texts_of(Language::English);
        let stems: BTreeSet<_> = english.keys().map(|name| stem(name)).collect();

        for language in Language::ALL {
            let texts = texts_of(language);
            let lines = file_of(language).lines();
            let lines = lines.filter(|line| !line.starts_with('#') && !line.is_empty());
            assert_eq!(
                texts.len(),
                lines.count(),
                "{language:?} says something twice"
            );
            let said: BTreeSet<_> = texts.keys().map(|name| stem(name)).collect();
            assert_eq!(said, stems, "{language:?}");

            // A number has a text for each way the language counts, and for no other.
            let ways: BTreeSet<_> = (0..=100).map(|it| language.way_to_count(it)).collect();
            for name in &stems {
                let counts = english.contains_key(format!("{name}.other").as_str());
                let has: BTreeSet<_> = ["one", "two", "few", "many", "other"]
                    .into_iter()
                    .filter(|way| texts.contains_key(format!("{name}.{way}").as_str()))
                    .collect();

                assert_eq!(
                    has,
                    if counts {
                        ways.clone()
                    } else {
                        BTreeSet::new()
                    },
                    "{language:?}: {name}"
                );
            }

            for (name, text) in texts {
                let original = english
                    .get(name)
                    .or_else(|| english.get(format!("{}.other", stem(name)).as_str()))
                    .unwrap();
                let (mut wanted, has) = (places(original), places(text));

                assert!(!text.trim().is_empty(), "{language:?}: {name}");
                // One or two of something may go without the number, as in "one" and "both".
                if [".one", ".two"].iter().any(|way| name.ends_with(way)) {
                    wanted.remove("number");
                    assert!(
                        wanted.is_subset(&has) && has.len() <= wanted.len() + 1,
                        "{language:?}: {name}"
                    );
                } else {
                    assert_eq!(has, wanted, "{language:?}: {name}");
                }
            }
        }
    }

    #[test]
    fn everything_that_is_said_is_there_and_nothing_else() {
        let code = code();
        let english = texts_of(Language::English);
        let said: BTreeSet<_> = code
            .split('"')
            .filter(|part| {
                english.contains_key(part) || english.contains_key(format!("{part}.other").as_str())
            })
            .collect();

        for name in english.keys() {
            assert!(
                said.contains(stem(name)) || said.contains(name),
                "nobody says {name}"
            );
        }

        // What is asked for by its name has one.
        for ask in ["say(\"", "say_with(\"", "say_number(\""] {
            for part in code.split(ask).skip(1) {
                let name = part.split('"').next().unwrap();

                assert!(said.contains(name), "there is no {name}");
            }
        }
    }

    #[test]
    fn fills_in_what_stands_in_braces() {
        assert_eq!(say("cancel"), "Cancel");
        assert_eq!(say("no such text"), "no such text");
        assert_eq!(
            say_with("from_to", &[("from", &3), ("to", &"{from}")]),
            "3 to {from}",
        );
        assert_eq!(say_with("from_to", &[("to", &7)]), "{from} to 7");
        assert_eq!(say_number("store.number", 1, &[]), "Store 1 change");
        assert_eq!(say_number("store.number", 2, &[]), "Store 2 changes");
        assert_eq!(say_number("cancel", 2, &[]), "");
        assert_eq!(fill("half {a brace", &[]), "half a brace");
    }

    #[test]
    fn sets_apart_what_may_run_the_other_way() {
        speak(Language::Arabic);

        let said = say_with("card.about.name", &[("name", &"Lantern Keep")]);
        assert!(said.contains("\u{2068}Lantern Keep\u{2069}"), "{said}");
        // Neither a number nor a word that runs the same way is set apart.
        let said = say_with("from_to", &[("from", &3), ("to", &say("cancel"))]);
        assert!(!said.contains('\u{2068}'), "{said}");
        let said = say_with("progress.short", &[("unlocked", &3), ("total", &7)]);
        assert!(said.starts_with("\u{200F}3"), "{said}");

        // The names of a list are, one by one, and not all of it once more.
        let list = say_list("list.and", ["Mac", "Linux"]);
        assert_eq!(list, "\u{2068}Mac\u{2069} و\u{2068}Linux\u{2069}");
        let said = say_with("twin.systems", &[("systems", &list)]);
        assert_eq!(said.matches('\u{2068}').count(), 2, "{said}");
        speak(Language::English);
        assert_eq!(
            say_with("card.about.name", &[("name", &"Tide")]),
            "About Tide"
        );
        assert_eq!(say_list("list.comma", ["a", "b", "c"]), "a, b, c");
        assert_eq!(say_list("list.comma", [""; 0]), "");
    }
}
