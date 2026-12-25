//! Reading and writing the two forms.

mod binary_reader;
mod binary_writer;
mod text_reader;

pub use binary_reader::{BinaryOptions, read_binary, read_binary_prefix, read_binary_with};
pub use binary_writer::write_binary;
pub use text_reader::read_text;
