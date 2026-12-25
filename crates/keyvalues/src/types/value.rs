//! What a name holds.

use super::Section;

/// What a name holds: a section of more named values, or a scalar.
///
/// The text form only knows sections and texts, so everything read from it that is not a
/// section is a [`Value::Text`]. The readings below make up for it: [`Value::to_i32`] reads a
/// number out of a text as readily as out of an integer.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// More named values.
    Section(Section),

    /// A text.
    Text(String),

    /// A signed 32-bit integer.
    Int32(i32),

    /// A 32-bit float.
    Float32(f32),

    /// A pointer, as the unsigned 32-bit integer it was written as.
    Pointer(u32),

    /// A color, as the unsigned 32-bit integer it was written as.
    Color(u32),

    /// An unsigned 64-bit integer.
    UInt64(u64),

    /// A signed 64-bit integer.
    Int64(i64),
}

impl Value {
    /// The section this value is, or `None` for a scalar.
    #[must_use]
    pub fn as_section(&self) -> Option<&Section> {
        match self {
            Self::Section(section) => Some(section),
            _ => None,
        }
    }

    /// The text this value is, or `None` for anything else.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The value held under `key`, when this value is a section that has it.
    ///
    /// It makes a path short to walk: `value.get("stats")?.get("1")?.get("name")`.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_section()?.get(key)
    }

    /// The value at the end of `path`, each step of it a key of the section before.
    #[must_use]
    pub fn at(&self, path: &[&str]) -> Option<&Value> {
        path.iter().try_fold(self, |value, key| value.get(key))
    }

    /// This value written out as text, or `None` for a section.
    ///
    /// A text is returned as it is, and a number in decimal.
    #[must_use]
    pub fn to_text(&self) -> Option<String> {
        match self {
            Self::Section(_) => None,
            Self::Text(text) => Some(text.clone()),
            Self::Int32(number) => Some(number.to_string()),
            Self::Float32(number) => Some(number.to_string()),
            Self::Pointer(number) | Self::Color(number) => Some(number.to_string()),
            Self::UInt64(number) => Some(number.to_string()),
            Self::Int64(number) => Some(number.to_string()),
        }
    }

    /// This value read as a signed 32-bit integer.
    ///
    /// A text is parsed, a float loses its fraction, and a 64-bit integer keeps its low 32
    /// bits, which is how Steam's own tools read a number wherever it was written.
    /// A section, a pointer, a color and a text that is not a number give `None`.
    #[must_use]
    pub fn to_i32(&self) -> Option<i32> {
        match self {
            Self::Text(text) => text.trim().parse().ok(),
            Self::Int32(number) => Some(*number),
            // A float out of range saturates, and one that is not a number becomes zero.
            #[allow(clippy::cast_possible_truncation)]
            Self::Float32(number) => Some(*number as i32),
            // Keeping the low 32 bits is the point: the bits are reinterpreted, not converted.
            #[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
            Self::UInt64(number) => Some(*number as u32 as i32),
            #[allow(clippy::cast_possible_truncation)]
            Self::Int64(number) => Some(*number as i32),
            Self::Section(_) | Self::Pointer(_) | Self::Color(_) => None,
        }
    }

    /// This value read as a 32-bit float.
    ///
    /// A text is parsed, and an integer becomes the nearest float.
    /// A section, a pointer, a color and a text that is not a number give `None`.
    #[must_use]
    pub fn to_f32(&self) -> Option<f32> {
        match self {
            Self::Text(text) => text.trim().parse().ok(),
            // The nearest float is what is asked for, precision lost or not.
            #[allow(clippy::cast_precision_loss)]
            Self::Int32(number) => Some(*number as f32),
            Self::Float32(number) => Some(*number),
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            Self::UInt64(number) => Some(*number as u32 as f32),
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            Self::Int64(number) => Some(*number as i32 as f32),
            Self::Section(_) | Self::Pointer(_) | Self::Color(_) => None,
        }
    }

    /// This value read as a yes or a no: whether its number is anything but zero.
    ///
    /// A section, a pointer, a color and a text that is not a whole number give `None`.
    #[must_use]
    pub fn to_bool(&self) -> Option<bool> {
        match self {
            Self::Text(text) => text.trim().parse::<i32>().ok().map(|number| number != 0),
            Self::Int32(number) => Some(*number != 0),
            #[allow(clippy::cast_possible_truncation)]
            Self::Float32(number) => Some(*number as i32 != 0),
            Self::UInt64(number) => Some(*number != 0),
            Self::Int64(number) => Some(*number != 0),
            Self::Section(_) | Self::Pointer(_) | Self::Color(_) => None,
        }
    }
}

impl From<Section> for Value {
    fn from(section: Section) -> Self {
        Self::Section(section)
    }
}

impl From<String> for Value {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<i32> for Value {
    fn from(number: i32) -> Self {
        Self::Int32(number)
    }
}

impl From<f32> for Value {
    fn from(number: f32) -> Self {
        Self::Float32(number)
    }
}

impl From<u64> for Value {
    fn from(number: u64) -> Self {
        Self::UInt64(number)
    }
}

impl From<i64> for Value {
    fn from(number: i64) -> Self {
        Self::Int64(number)
    }
}
