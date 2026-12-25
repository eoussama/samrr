//! The interface everything else is reached through.

use std::ffi::{c_char, c_void};

use super::{This, Unused};

/// Gives the interface of a version for a connected user.
pub(crate) type GetInterface =
    unsafe extern "C" fn(This, user: i32, pipe: i32, *const c_char) -> *mut c_void;

/// The methods of `ISteamClient`, version 018.
#[repr(C)]
pub(crate) struct ClientTable {
    pub create_steam_pipe: unsafe extern "C" fn(This) -> i32,
    pub release_steam_pipe: unsafe extern "C" fn(This, pipe: i32) -> bool,
    pub connect_to_global_user: unsafe extern "C" fn(This, pipe: i32) -> i32,
    create_local_user: Unused,
    pub release_user: unsafe extern "C" fn(This, pipe: i32, user: i32),
    pub get_user: GetInterface,
    get_game_server: Unused,
    set_local_ip_binding: Unused,
    get_friends: Unused,
    pub get_utils: unsafe extern "C" fn(This, pipe: i32, *const c_char) -> *mut c_void,
    get_matchmaking: Unused,
    get_matchmaking_servers: Unused,
    get_generic_interface: Unused,
    pub get_user_stats: GetInterface,
    get_game_server_stats: Unused,
    pub get_apps: GetInterface,
}
