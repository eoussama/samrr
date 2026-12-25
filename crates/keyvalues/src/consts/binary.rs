//! The byte that starts each value of the binary form, and says what follows its key.

/// A section: more named values follow, up to an end marker.
pub(crate) const TYPE_SECTION: u8 = 0x00;

/// A text: its bytes follow, up to a zero byte.
pub(crate) const TYPE_TEXT: u8 = 0x01;

/// A signed 32-bit integer, little-endian.
pub(crate) const TYPE_INT32: u8 = 0x02;

/// A 32-bit float, little-endian.
pub(crate) const TYPE_FLOAT32: u8 = 0x03;

/// A pointer, kept as an unsigned 32-bit integer.
pub(crate) const TYPE_POINTER: u8 = 0x04;

/// A wide text, which no file Steam writes holds and Steam itself refuses to read.
pub(crate) const TYPE_WIDE_TEXT: u8 = 0x05;

/// A color, kept as an unsigned 32-bit integer.
pub(crate) const TYPE_COLOR: u8 = 0x06;

/// An unsigned 64-bit integer, little-endian.
pub(crate) const TYPE_UINT64: u8 = 0x07;

/// The end of a section. It has no key and no value.
pub(crate) const TYPE_END: u8 = 0x08;

/// A signed 64-bit integer, little-endian.
pub(crate) const TYPE_INT64: u8 = 0x0A;

/// The end of a section, as some newer files write it.
pub(crate) const TYPE_END_ALTERNATE: u8 = 0x0B;
