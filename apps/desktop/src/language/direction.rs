//! Laying things out in the direction a language is read.

use gpui_kit::prelude::*;
use gpui_kit::{Div, SharedString, div, rems};

use super::texts::{
    FROM_THE_RIGHT, SET_APART, SET_APART_UNTIL, has_letters_from_the_left, spoken_language,
};

/// Whether the language that is spoken is read from right to left.
pub(crate) fn is_from_the_right() -> bool {
    spoken_language().is_from_the_right()
}

/// Things beside each other, the first one where reading starts.
///
/// The one of the components always starts at the left.
pub(crate) fn h_flex() -> Div {
    let row = div().flex().items_center();

    if is_from_the_right() {
        row.flex_row_reverse()
    } else {
        row.flex_row()
    }
}

/// A text that may take more than one line.
///
/// What draws the window breaks a text from right to left at the wrong end. So each word of one is
/// put in its place here, and those beside each other that run the other way stay together.
pub(crate) fn prose(text: impl Into<SharedString>) -> Div {
    let text = text.into();

    if !is_from_the_right() {
        return div().child(text);
    }

    h_flex().flex_wrap().gap_x(rems(0.25)).children(
        phrases(&text)
            .into_iter()
            .map(|phrase| div().max_w_full().child(phrase)),
    )
}

/// The words of a text, with those that run from left to right as one.
///
/// What was set apart when it was filled in stays whole, whatever is in it: a name such as "7 Days
/// to Die", or where a file is.
fn phrases(text: &str) -> Vec<String> {
    let mut phrases: Vec<(bool, String)> = Vec::new();
    let mut is_apart = false;
    let words = text.split(|letter: char| {
        is_apart = letter == SET_APART || is_apart && letter != SET_APART_UNTIL;

        !is_apart && letter.is_whitespace()
    });

    for word in words.filter(|word| !word.is_empty()) {
        let is_from_the_left = has_letters_from_the_left(word);
        // A number belongs to the name before it, as that of a version does.
        let goes_on = is_from_the_left || !word.chars().any(char::is_alphabetic);

        match phrases.last_mut() {
            Some((true, phrase)) if goes_on => {
                phrase.push(' ');
                phrase.push_str(word);
            }
            _ => phrases.push((is_from_the_left, format!("{FROM_THE_RIGHT}{word}"))),
        }
    }

    phrases.into_iter().map(|(_, phrase)| phrase).collect()
}

#[cfg(test)]
mod tests {
    use super::super::{Language, say_with, speak};
    use super::*;

    #[test]
    fn a_row_begins_where_reading_starts() {
        let direction = |language| {
            speak(language);
            let direction = h_flex().style().flex_direction;
            speak(Language::English);

            direction
        };

        assert_eq!(direction(Language::French), direction(Language::Japanese));
        assert_ne!(direction(Language::French), direction(Language::Arabic));
    }

    #[test]
    fn only_a_text_from_the_right_is_put_together_word_by_word() {
        let is_in_pieces = |language| {
            speak(language);
            let is_in_pieces = prose("7").style().flex_wrap.is_some();
            speak(Language::English);

            is_in_pieces
        };

        assert!(is_in_pieces(Language::Arabic));
        assert!(!is_in_pieces(Language::Korean));
    }

    #[test]
    fn words_that_run_the_other_way_stay_together() {
        assert_eq!(
            phrases("صدر Samrr 0.4.0 في 7 مارس"),
            [
                "\u{200F}صدر",
                "\u{200F}Samrr 0.4.0",
                "\u{200F}في",
                "\u{200F}7",
                "\u{200F}مارس"
            ],
        );
    }

    #[test]
    fn what_was_filled_in_stays_whole() {
        speak(Language::Arabic);
        let game = say_with("trouble.nothing.text", &[("game", &"7 Days to Die")]);
        let file = say_with(
            "file.saved",
            &[("file", &"/home/me/Keep نسخة احتياطية 2026.json")],
        );
        speak(Language::English);

        for (text, whole) in [
            (game, "\u{2068}7 Days to Die\u{2069}"),
            (
                file,
                "\u{2068}/home/me/Keep نسخة احتياطية 2026.json\u{2069}",
            ),
        ] {
            let phrases = phrases(&text);

            assert!(phrases.len() > 1, "{phrases:?}");
            assert!(
                phrases.iter().any(|phrase| phrase.contains(whole)),
                "{phrases:?}"
            );
        }
    }
}
