//! Reading and writing the two forms.

mod binary_reader;
mod binary_writer;
mod text_reader;

pub use binary_reader::{read_binary, read_binary_with_keys};
pub use binary_writer::write_binary;
pub use text_reader::read_text;
