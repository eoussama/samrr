//! Writing the binary form.

use crate::consts::{
    TYPE_COLOR, TYPE_END, TYPE_FLOAT32, TYPE_INT32, TYPE_INT64, TYPE_POINTER, TYPE_SECTION,
    TYPE_TEXT, TYPE_UINT64,
};
use crate::types::{Section, Value};

/// Write a section as a whole binary file, with its keys spelled out.
///
/// [`read_binary`](crate::read_binary) reads back what was written. A key or a text is
/// written up to its first zero byte, should it have one, since the zero byte is what ends it
/// in the file.
#[must_use]
pub fn write_binary(section: &Section) -> Vec<u8> {
    let mut bytes = Vec::new();
    write_section(section, &mut bytes);

    bytes
}

/// Write the named values of a section, then its end marker.
fn write_section(section: &Section, bytes: &mut Vec<u8>) {
    for entry in section {
        bytes.push(kind_of(&entry.value));
        write_text(&entry.key, bytes);

        match &entry.value {
            Value::Section(children) => write_section(children, bytes),
            Value::Text(text) => write_text(text, bytes),
            Value::Int32(number) => bytes.extend_from_slice(&number.to_le_bytes()),
            Value::Float32(number) => bytes.extend_from_slice(&number.to_le_bytes()),
            Value::Pointer(number) | Value::Color(number) => {
                bytes.extend_from_slice(&number.to_le_bytes());
            }
            Value::UInt64(number) => bytes.extend_from_slice(&number.to_le_bytes()),
            Value::Int64(number) => bytes.extend_from_slice(&number.to_le_bytes()),
        }
    }

    bytes.push(TYPE_END);
}

/// Write a text and the zero byte that ends it.
fn write_text(text: &str, bytes: &mut Vec<u8>) {
    let end = text
        .bytes()
        .position(|byte| byte == 0)
        .unwrap_or(text.len());

    bytes.extend_from_slice(&text.as_bytes()[..end]);
    bytes.push(0);
}

/// The type byte a value is written with.
fn kind_of(value: &Value) -> u8 {
    match value {
        Value::Section(_) => TYPE_SECTION,
        Value::Text(_) => TYPE_TEXT,
        Value::Int32(_) => TYPE_INT32,
        Value::Float32(_) => TYPE_FLOAT32,
        Value::Pointer(_) => TYPE_POINTER,
        Value::Color(_) => TYPE_COLOR,
        Value::UInt64(_) => TYPE_UINT64,
        Value::Int64(_) => TYPE_INT64,
    }
}
