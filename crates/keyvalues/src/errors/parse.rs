//! Why a file could not be read.

use thiserror::Error;

/// Why a file could not be read as KeyValues.
///
/// A binary file is located by the offset of the byte that could not be read, and a text file
/// by its line, counted from one.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ParseError {
    /// The binary data stops in the middle of a key, a value or a section.
    #[error("the data ends in the middle of a value, at byte {offset}")]
    UnexpectedEnd {
        /// Where the missing bytes were expected.
        offset: usize,
    },

    /// A value starts with a type byte the format does not have.
    #[error("the value at byte {offset} has the unknown type {kind:#04x}")]
    UnknownType {
        /// The type byte that was read.
        kind: u8,
        /// Where the type byte is.
        offset: usize,
    },

    /// A value is a wide text, which Steam itself refuses to read.
    #[error("the value at byte {offset} is a wide text, which is not supported")]
    WideText {
        /// Where the type byte is.
        offset: usize,
    },

    /// A key is given as an index that the table of keys does not hold.
    #[error("the key at byte {offset} is number {index} of a table that does not hold it")]
    UnknownKey {
        /// The index that was read.
        index: u32,
        /// Where the index is.
        offset: usize,
    },

    /// Sections nest deeper than [`MAX_DEPTH`](crate::MAX_DEPTH).
    #[error("sections nest deeper than {limit} levels")]
    TooDeep {
        /// The depth that was exceeded.
        limit: usize,
    },

    /// The text ends inside a quoted token.
    #[error("line {line}: the quoted text that starts here never ends")]
    UnclosedQuote {
        /// The line the quote opens on.
        line: usize,
    },

    /// The text ends inside a section.
    #[error("line {line}: the section that starts here never ends")]
    UnclosedSection {
        /// The line the section opens on.
        line: usize,
    },

    /// A section is closed that was never opened.
    #[error("line {line}: a section ends here that was never started")]
    UnexpectedClose {
        /// The line of the closing brace.
        line: usize,
    },

    /// A key is followed by nothing, or a section starts without a key.
    #[error("line {line}: a key is missing its value, or a section its key")]
    MissingValue {
        /// The line of the token that has no partner.
        line: usize,
    },
}
