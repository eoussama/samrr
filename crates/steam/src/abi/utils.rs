//! The interface that knows which app a program runs as.

use super::{This, Unused};

/// The methods of `ISteamUtils`, version 005.
#[repr(C)]
pub(crate) struct UtilsTable {
    get_seconds_since_app_active: Unused,
    get_seconds_since_computer_active: Unused,
    get_connected_universe: Unused,
    get_server_real_time: Unused,
    get_ip_country: Unused,
    get_image_size: Unused,
    get_image_rgba: Unused,
    get_cser_ip_port: Unused,
    get_current_battery_power: Unused,
    pub get_app_id: unsafe extern "C" fn(This) -> u32,
}
