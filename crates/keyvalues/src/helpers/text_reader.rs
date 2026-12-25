//! Reading the text form, known as VDF.

use std::iter::Peekable;
use std::str::Chars;

use crate::consts::MAX_DEPTH;
use crate::errors::ParseError;
use crate::types::{Section, Value};

/// Read a whole text file.
///
/// A file is a run of keys, each followed by its value: a text, or a section between braces
/// that holds more of the same. A token is quoted, or runs up to the next blank, quote or
/// brace. Inside quotes, a backslash escapes a quote, a backslash, and the `n` and `t` of a
/// line feed and a tab. A `//` outside quotes starts a comment that runs to the end of the
/// line, and a condition between brackets after a value, such as `[$WIN32]`, is skipped.
///
/// Every value that is not a section is a [`Value::Text`], numbers included.
///
/// # Errors
///
/// A [`ParseError`] that names the line where the text stops making sense.
pub fn read_text(text: &str) -> Result<Section, ParseError> {
    let mut lexer = Lexer {
        chars: text.chars().peekable(),
        line: 1,
    };

    read_section(&mut lexer, None, 0)
}

/// Read keys and values up to the brace that closes the section, or up to the end of the
/// text for the file itself, which no brace opened.
fn read_section(
    lexer: &mut Lexer<'_>,
    opened_on: Option<usize>,
    depth: usize,
) -> Result<Section, ParseError> {
    if depth > MAX_DEPTH {
        return Err(ParseError::TooDeep { limit: MAX_DEPTH });
    }

    let mut section = Section::new();

    loop {
        let key = match lexer.token()? {
            Some((Token::Text(key), _)) => key,
            Some((Token::Open, line)) => return Err(ParseError::MissingValue { line }),
            Some((Token::Close, line)) => {
                return match opened_on {
                    Some(_) => Ok(section),
                    None => Err(ParseError::UnexpectedClose { line }),
                };
            }
            None => {
                return match opened_on {
                    Some(line) => Err(ParseError::UnclosedSection { line }),
                    None => Ok(section),
                };
            }
        };

        let value = match lexer.token()? {
            Some((Token::Text(text), _)) => Value::Text(text),
            Some((Token::Open, line)) => {
                Value::Section(read_section(lexer, Some(line), depth + 1)?)
            }
            Some((Token::Close, line)) => return Err(ParseError::MissingValue { line }),
            None => return Err(ParseError::MissingValue { line: lexer.line }),
        };

        section.push(key, value);
    }
}

/// One piece of the text.
enum Token {
    /// A key or a text value, quoted or not, with its escapes resolved.
    Text(String),

    /// The brace that opens a section.
    Open,

    /// The brace that closes a section.
    Close,
}

/// A cursor over the characters being read, which knows the line it is on.
struct Lexer<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
}

impl Lexer<'_> {
    /// The next token and the line it starts on, or `None` at the end of the text.
    fn token(&mut self) -> Result<Option<(Token, usize)>, ParseError> {
        loop {
            self.skip_blanks_and_comments();

            let line = self.line;
            let Some(first) = self.next() else {
                return Ok(None);
            };

            let token = match first {
                '{' => Token::Open,
                '}' => Token::Close,
                '"' => Token::Text(self.quoted(line)?),
                '[' => {
                    self.condition();
                    continue;
                }
                other => Token::Text(self.bare(other)),
            };

            return Ok(Some((token, line)));
        }
    }

    /// The next character, counting the lines that go by.
    fn next(&mut self) -> Option<char> {
        let next = self.chars.next();

        if next == Some('\n') {
            self.line += 1;
        }

        next
    }

    /// Move past blanks, and past comments, which run from `//` to the end of their line.
    fn skip_blanks_and_comments(&mut self) {
        while let Some(&next) = self.chars.peek() {
            if next.is_whitespace() {
                self.next();
            } else if next == '/' && self.starts_comment() {
                while let Some(skipped) = self.next() {
                    if skipped == '\n' {
                        break;
                    }
                }
            } else {
                break;
            }
        }
    }

    /// Whether the slash the cursor is on is followed by a second one.
    fn starts_comment(&self) -> bool {
        let mut ahead = self.chars.clone();
        ahead.next();

        ahead.next() == Some('/')
    }

    /// Read a quoted token, whose opening quote is already taken.
    fn quoted(&mut self, opened_on: usize) -> Result<String, ParseError> {
        let mut text = String::new();

        loop {
            match self.next() {
                None => return Err(ParseError::UnclosedQuote { line: opened_on }),
                Some('"') => return Ok(text),
                Some('\\') => match self.next() {
                    None => return Err(ParseError::UnclosedQuote { line: opened_on }),
                    Some('n') => text.push('\n'),
                    Some('t') => text.push('\t'),
                    Some(escaped @ ('"' | '\\')) => text.push(escaped),
                    // Any other backslash is one that was meant, as in a path left unescaped.
                    Some(other) => {
                        text.push('\\');
                        text.push(other);
                    }
                },
                Some(other) => text.push(other),
            }
        }
    }

    /// Read a token without quotes, whose first character is already taken.
    fn bare(&mut self, first: char) -> String {
        let mut text = String::from(first);

        while let Some(&next) = self.chars.peek() {
            if next.is_whitespace() || matches!(next, '"' | '{' | '}') {
                break;
            }

            text.push(next);
            self.next();
        }

        text
    }

    /// Move past a condition, whose opening bracket is already taken.
    fn condition(&mut self) {
        while let Some(skipped) = self.next() {
            if skipped == ']' || skipped == '\n' {
                break;
            }
        }
    }
}
