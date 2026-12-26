//! The names and numbers the client goes by.

use std::ffi::CStr;
use std::time::Duration;

/// The environment variable the client reads the app a program runs as from.
///
/// It has to be set when the program starts, so whoever starts it sets it.
pub const APP_ID_ENV: &str = "SteamAppId";

/// What else Steam tells a program it starts itself about which game it is, and what every program
/// that one starts is told too.
pub const GAME_ID_ENVS: [&str; 2] = ["SteamGameId", "SteamOverlayGameId"];

/// The language texts are in when the client does not say which one the player uses.
pub(crate) const DEFAULT_LANGUAGE: &str = "english";

/// The version of the interface everything else is reached through.
pub(crate) const CLIENT_VERSION: &CStr = c"SteamClient018";

/// The version of the interface that knows the account.
pub(crate) const USER_VERSION: &CStr = c"SteamUser012";

/// The version of the interface that knows achievements and statistics.
pub(crate) const USER_STATS_VERSION: &CStr = c"STEAMUSERSTATS_INTERFACE_VERSION013";

/// The version of the interface that knows what the account owns.
pub(crate) const APPS_VERSION: &CStr = c"STEAMAPPS_INTERFACE_VERSION008";

/// The version of the interface that knows the names of apps. Later ones dropped it.
pub(crate) const APP_DATA_VERSION: &CStr = c"STEAMAPPS_INTERFACE_VERSION001";

/// The version of the interface that knows which app a program runs as.
pub(crate) const UTILS_VERSION: &CStr = c"SteamUtils005";

/// The callback that says a request is done.
pub(crate) const CALL_COMPLETED: i32 = 703;

/// The callback that says the achievements and statistics of a player were received.
pub(crate) const STATS_RECEIVED: i32 = 1101;

/// The callback that says the achievements and statistics of the player were stored.
pub(crate) const STATS_STORED: i32 = 1102;

/// The result that says all went well.
pub(crate) const RESULT_OK: i32 = 1;

/// The result of what Steam has nothing to give for.
pub(crate) const RESULT_FAIL: i32 = 2;

/// The result that says a value went against the limits of its statistic.
pub(crate) const RESULT_INVALID_PARAM: i32 = 8;

/// The part of a game's number that is the number of its app, as far as there is room for it.
pub(crate) const APP_ID_MASK: u64 = 0x00FF_FFFF;

/// The most a name or another fact about an app takes, its final zero included.
pub(crate) const APP_DATA_LENGTH: usize = 1024;

/// How long to wait between two looks for a callback.
pub(crate) const POLL_INTERVAL: Duration = Duration::from_millis(10);
