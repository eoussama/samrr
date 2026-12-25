//! Valve's KeyValues format, read from its binary and its text form.
//!
//! Steam keeps much of what it knows in KeyValues: a tree of named values, where a value is
//! either a scalar or a section of more named values. A [`Section`] is that tree.

mod types;

pub use types::{Entry, Section, Value};
