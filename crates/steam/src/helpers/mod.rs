//! Loading the client library, and passing texts to and from it.

mod library;
mod text;

pub(crate) use library::{ClientLibrary, missing};
pub(crate) use text::{owned_text, text_in};
