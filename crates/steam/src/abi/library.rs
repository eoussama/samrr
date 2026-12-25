//! The functions the client library exports.

use std::ffi::{c_char, c_int, c_void};

use super::CallbackMessage;

/// Gives the interface of a version, or null and a reason when it has none.
pub(crate) type CreateInterface =
    unsafe extern "C" fn(version: *const c_char, result: *mut c_int) -> *mut c_void;

/// Gives the next callback of a pipe, and tells whether there was one.
pub(crate) type GetCallback =
    unsafe extern "C" fn(pipe: i32, message: *mut CallbackMessage, call: *mut u64) -> bool;

/// Lets go of the callback a pipe gave last, which is what makes room for the next one.
pub(crate) type FreeLastCallback = unsafe extern "C" fn(pipe: i32);
