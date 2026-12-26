//! Laying things out in the direction a language is read.

use gpui_kit::prelude::*;
use gpui_kit::{
    AbsoluteLength, DefiniteLength, Div, JustifyContent, Length, SharedString, div, rems,
};

use super::texts::{FROM_THE_RIGHT, has_letters_from_the_left, spoken_language};

/// Whether the language that is spoken is read from right to left.
pub(crate) fn is_from_the_right() -> bool {
    spoken_language().is_from_the_right()
}

/// Things beside each other, the first one where reading starts.
pub(crate) fn h_flex() -> Div {
    div().in_a_row()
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

    div().in_a_row().flex_wrap().gap_x(rems(0.25)).children(
        phrases(&text)
            .into_iter()
            .map(|phrase| div().max_w_full().child(phrase)),
    )
}

/// The words of a text, with those that run from left to right as one.
fn phrases(text: &str) -> Vec<String> {
    let mut phrases: Vec<(bool, String)> = Vec::new();

    for word in text.split_whitespace() {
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

/// What is on the side where reading starts, or where it ends.
pub(crate) trait Directed: Styled + Sized {
    /// What is in it beside each other, the first one where reading starts.
    fn in_a_row(self) -> Self {
        let row = self.flex().items_center();

        if is_from_the_right() {
            row.flex_row_reverse()
        } else {
            row.flex_row()
        }
    }

    /// Room on the inside, where reading starts.
    fn pad_start(self, length: impl Into<DefiniteLength> + Clone) -> Self {
        if is_from_the_right() {
            self.pr(length)
        } else {
            self.pl(length)
        }
    }

    /// Room on the inside, where reading ends.
    fn pad_end(self, length: impl Into<DefiniteLength> + Clone) -> Self {
        if is_from_the_right() {
            self.pl(length)
        } else {
            self.pr(length)
        }
    }

    /// Room on the outside, where reading starts.
    fn space_start(self, length: impl Into<Length> + Clone) -> Self {
        if is_from_the_right() {
            self.mr(length)
        } else {
            self.ml(length)
        }
    }

    /// Room on the outside, where reading ends.
    fn space_end(self, length: impl Into<Length> + Clone) -> Self {
        if is_from_the_right() {
            self.ml(length)
        } else {
            self.mr(length)
        }
    }

    /// So far from where reading starts, in what it is placed in.
    fn at_start(self, length: impl Into<Length> + Clone) -> Self {
        if is_from_the_right() {
            self.right(length)
        } else {
            self.left(length)
        }
    }

    /// So far from where reading ends, in what it is placed in.
    fn at_end(self, length: impl Into<Length> + Clone) -> Self {
        if is_from_the_right() {
            self.left(length)
        } else {
            self.right(length)
        }
    }

    /// A line where reading starts.
    fn line_start(mut self, width: impl Into<AbsoluteLength>) -> Self {
        let widths = &mut self.style().border_widths;

        if is_from_the_right() {
            widths.right = Some(width.into());
        } else {
            widths.left = Some(width.into());
        }

        self
    }

    /// Text along the side where reading starts.
    fn text_start(self) -> Self {
        if is_from_the_right() {
            self.text_right()
        } else {
            self.text_left()
        }
    }

    /// Text along the side where reading ends.
    fn text_end(self) -> Self {
        if is_from_the_right() {
            self.text_left()
        } else {
            self.text_right()
        }
    }

    /// Everything in a row at its end.
    fn to_the_end(mut self) -> Self {
        self.style().justify_content = Some(JustifyContent::FlexEnd);
        self
    }
}

impl<T: Styled> Directed for T {}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::super::{Language, speak};
    use super::*;

    #[test]
    fn everything_has_a_side_where_reading_starts_and_one_where_it_ends() {
        let laid_out = |language| {
            speak(language);
            let mut it = h_flex()
                .pad_start(px(1.))
                .pad_end(px(2.))
                .space_start(px(3.))
                .space_end(px(4.))
                .at_start(px(5.))
                .at_end(px(6.))
                .line_start(px(7.))
                .to_the_end();
            speak(Language::English);

            it.style().clone()
        };
        let (left, right) = (laid_out(Language::French), laid_out(Language::Arabic));

        assert_eq!(left.padding.left, Some(px(1.).into()));
        assert_eq!(left.padding.right, Some(px(2.).into()));
        assert_eq!(left.margin.left, Some(px(3.).into()));
        assert_eq!(left.inset.left, Some(px(5.).into()));
        assert_eq!(left.border_widths.left, Some(px(7.).into()));
        assert_eq!(left.justify_content, right.justify_content);
        assert_ne!(left.flex_direction, right.flex_direction);

        assert_eq!(left.padding.left, right.padding.right);
        assert_eq!(left.padding.right, right.padding.left);
        assert_eq!(left.margin.left, right.margin.right);
        assert_eq!(left.margin.right, right.margin.left);
        assert_eq!(left.inset.left, right.inset.right);
        assert_eq!(left.inset.right, right.inset.left);
        assert_eq!(left.border_widths.left, right.border_widths.right);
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
    fn a_text_starts_where_reading_does() {
        let aligned = |language, align: fn(Div) -> Div| {
            speak(language);
            let mut it = align(div());
            speak(Language::English);

            it.style().text.text_align
        };
        let start: fn(Div) -> Div = Div::text_start;
        let end: fn(Div) -> Div = Div::text_end;

        assert_eq!(
            aligned(Language::German, start),
            aligned(Language::Arabic, end)
        );
        assert_eq!(
            aligned(Language::German, end),
            aligned(Language::Arabic, start)
        );
        assert_ne!(
            aligned(Language::German, start),
            aligned(Language::German, end)
        );
    }
}
