//! Writing what is said on a line, and reading it back.

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::consts::MARKER;

/// Write a message on a line of its own.
pub(crate) fn encode<T: Serialize>(message: &T) -> serde_json::Result<String> {
    Ok(format!("\n{MARKER}{}\n", serde_json::to_string(message)?))
}

/// Read the message on a line, or `None` when the line is not one of the conversation.
pub(crate) fn decode<T: DeserializeOwned>(line: &str) -> Option<serde_json::Result<T>> {
    Some(serde_json::from_str(line.strip_prefix(MARKER)?.trim_end()))
}
