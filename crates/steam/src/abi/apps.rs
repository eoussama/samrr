//! The interfaces that know what the account owns, and what apps are called.

use std::ffi::{c_char, c_int};

use super::{This, Unused};

/// The methods of `ISteamApps`, version 008.
#[repr(C)]
pub(crate) struct AppsTable {
    is_subscribed: Unused,
    is_low_violence: Unused,
    is_cybercafe: Unused,
    is_vac_banned: Unused,
    pub get_current_game_language: unsafe extern "C" fn(This) -> *const c_char,
    get_available_game_languages: Unused,
    pub is_subscribed_app: unsafe extern "C" fn(This, app_id: u32) -> bool,
}

/// The methods of `ISteamApps`, version 001.
#[repr(C)]
pub(crate) struct AppDataTable {
    pub get_app_data: unsafe extern "C" fn(
        This,
        app_id: u32,
        key: *const c_char,
        value: *mut c_char,
        length: c_int,
    ) -> c_int,
}
