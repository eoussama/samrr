//! Passing texts from the client library.

use std::ffi::{CStr, c_char};

/// A copy of the text at `text`, or `None` when there is none or it is empty.
///
/// # Safety
///
/// `text` is null, or a text that ends with a zero byte and does not change meanwhile.
pub(crate) unsafe fn owned_text(text: *const c_char) -> Option<String> {
    if text.is_null() {
        return None;
    }

    // SAFETY: the caller vouches for the text.
    let text = unsafe { CStr::from_ptr(text) };

    Some(text.to_string_lossy().into_owned()).filter(|text| !text.is_empty())
}

/// The text a buffer was filled with, up to its first zero byte, or `None` when it is empty.
pub(crate) fn text_in(buffer: &[u8]) -> Option<String> {
    let text = buffer.split(|byte| *byte == 0).next()?;

    Some(String::from_utf8_lossy(text).into_owned()).filter(|text| !text.is_empty())
}
