//! What the fake client is known by.

/// The client library, compiled for this platform.
pub(crate) const CLIENT_LIBRARY: &str = env!("FAKE_STEAM_CLIENT");

/// The environment variable that names the file the client library knows everything from.
pub const STATE_ENV: &str = "FAKE_STEAM_STATE";

/// The environment variable that says which app a program runs as.
pub const APP_ID_ENV: &str = "SteamAppId";

/// The account that is signed in.
pub const STEAM_ID: u64 = 76_561_197_960_287_930;

/// The part of [`STEAM_ID`] that names the folder of the account.
pub const ACCOUNT_ID: u32 = 22_202;

/// The time every achievement is unlocked at, in seconds since 1970.
pub const STORE_TIME: u32 = 1_735_100_000;
