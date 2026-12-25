//! Valve's KeyValues format, read from its binary and its text form.
//!
//! Steam keeps much of what it knows in KeyValues: a tree of named values, where a value is
//! either a scalar or a section of more named values. The same tree is written in two ways.
//! The binary form holds what the client caches, such as the achievements and statistics a
//! game defines. The text form, known as VDF, holds what it configures, such as the folders
//! games are installed in.
//!
//! [`read_binary`] and [`read_text`] turn either form into a [`Section`], and [`write_binary`]
//! turns a [`Section`] back into the binary form.

mod consts;
mod errors;
mod helpers;
mod types;

pub use consts::MAX_DEPTH;
pub use errors::ParseError;
pub use helpers::{
    BinaryOptions, read_binary, read_binary_prefix, read_binary_with, read_text, write_binary,
};
pub use types::{Entry, Section, Value};
