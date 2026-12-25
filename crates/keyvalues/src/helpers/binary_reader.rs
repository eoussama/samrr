//! Reading the binary form.

use crate::consts::{
    MAX_DEPTH, TYPE_COLOR, TYPE_END, TYPE_END_ALTERNATE, TYPE_FLOAT32, TYPE_INT32, TYPE_INT64,
    TYPE_POINTER, TYPE_SECTION, TYPE_TEXT, TYPE_UINT64, TYPE_WIDE_TEXT,
};
use crate::errors::ParseError;
use crate::types::{Section, Value};

/// Read a whole binary file whose keys are spelled out.
///
/// The file is a section without a name: its named values follow one another up to an end
/// marker, or up to the end of the data.
///
/// # Errors
///
/// A [`ParseError`] that says where the data stops making sense.
pub fn read_binary(bytes: &[u8]) -> Result<Section, ParseError> {
    read_binary_with_keys(bytes, None)
}

/// Read a whole binary file that may take its keys from a table.
///
/// With `keys`, the file writes each key as a 32-bit index into them instead of spelling it
/// out. Without, this is [`read_binary`].
///
/// # Errors
///
/// A [`ParseError`] that says where the data stops making sense.
pub fn read_binary_with_keys(bytes: &[u8], keys: Option<&[String]>) -> Result<Section, ParseError> {
    Reader {
        bytes,
        offset: 0,
        keys,
    }
    .section(0)
}

/// A cursor over the bytes being read.
struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
    keys: Option<&'a [String]>,
}

impl Reader<'_> {
    /// Read named values up to the end marker of the section they are in.
    ///
    /// Only the outermost section may end with the data instead of a marker.
    fn section(&mut self, depth: usize) -> Result<Section, ParseError> {
        if depth > MAX_DEPTH {
            return Err(ParseError::TooDeep { limit: MAX_DEPTH });
        }

        let mut section = Section::new();

        loop {
            if depth == 0 && self.offset == self.bytes.len() {
                return Ok(section);
            }

            let start = self.offset;
            let kind = self.byte()?;

            if kind == TYPE_END || kind == TYPE_END_ALTERNATE {
                return Ok(section);
            }

            if !is_value(kind) {
                return Err(ParseError::UnknownType {
                    kind,
                    offset: start,
                });
            }

            let key = self.key()?;
            let value = match kind {
                TYPE_SECTION => Value::Section(self.section(depth + 1)?),
                TYPE_TEXT => Value::Text(self.text()?),
                TYPE_INT32 => Value::Int32(i32::from_le_bytes(self.array()?)),
                TYPE_FLOAT32 => Value::Float32(f32::from_le_bytes(self.array()?)),
                TYPE_POINTER => Value::Pointer(u32::from_le_bytes(self.array()?)),
                TYPE_COLOR => Value::Color(u32::from_le_bytes(self.array()?)),
                TYPE_UINT64 => Value::UInt64(u64::from_le_bytes(self.array()?)),
                TYPE_INT64 => Value::Int64(i64::from_le_bytes(self.array()?)),
                _ => return Err(ParseError::WideText { offset: start }),
            };

            section.push(key, value);
        }
    }

    /// Read a key: a text, or the index of one in the table of keys.
    fn key(&mut self) -> Result<String, ParseError> {
        let Some(keys) = self.keys else {
            return self.text();
        };

        let offset = self.offset;
        let index = u32::from_le_bytes(self.array()?);

        usize::try_from(index)
            .ok()
            .and_then(|position| keys.get(position))
            .cloned()
            .ok_or(ParseError::UnknownKey { index, offset })
    }

    /// Read one byte.
    fn byte(&mut self) -> Result<u8, ParseError> {
        let [byte] = self.array()?;

        Ok(byte)
    }

    /// Read exactly `N` bytes.
    fn array<const N: usize>(&mut self) -> Result<[u8; N], ParseError> {
        let array = self.bytes[self.offset..]
            .first_chunk()
            .ok_or(ParseError::UnexpectedEnd {
                offset: self.bytes.len(),
            })?;
        self.offset += N;

        Ok(*array)
    }

    /// Read a text up to its zero byte. Bytes that are not UTF-8 are replaced, not refused:
    /// a name that reads badly is worth more than a file that does not read at all.
    fn text(&mut self) -> Result<String, ParseError> {
        let rest = &self.bytes[self.offset..];
        let Some(length) = rest.iter().position(|byte| *byte == 0) else {
            return Err(ParseError::UnexpectedEnd {
                offset: self.bytes.len(),
            });
        };

        let text = String::from_utf8_lossy(&rest[..length]).into_owned();
        self.offset += length + 1;

        Ok(text)
    }
}

/// Whether a type byte starts a named value, as opposed to ending a section or meaning nothing.
fn is_value(kind: u8) -> bool {
    matches!(
        kind,
        TYPE_SECTION
            | TYPE_TEXT
            | TYPE_INT32
            | TYPE_FLOAT32
            | TYPE_POINTER
            | TYPE_WIDE_TEXT
            | TYPE_COLOR
            | TYPE_UINT64
            | TYPE_INT64
    )
}
