//! The interface that knows the account.

use super::{This, Unused};

/// Gives the account that is signed in.
///
/// The method returns an object that holds one 64-bit number. Microsoft's compiler has the
/// caller say where to put it, right after the object the method is called on.
#[cfg(windows)]
pub(crate) type GetSteamId = unsafe extern "C" fn(This, id: *mut u64) -> *mut u64;

/// Gives the account that is signed in.
///
/// The method returns an object that holds one 64-bit number, which every compiler but
/// Microsoft's returns as the number itself.
#[cfg(not(windows))]
pub(crate) type GetSteamId = unsafe extern "C" fn(This) -> u64;

/// The methods of `ISteamUser`, version 012.
#[repr(C)]
pub(crate) struct UserTable {
    get_user: Unused,
    pub is_logged_on: unsafe extern "C" fn(This) -> bool,
    pub get_steam_id: GetSteamId,
}
