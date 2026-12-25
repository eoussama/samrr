//! The environment variables that say where Steam is, for when it is somewhere unusual.

/// The folder Steam is installed in. When it is set, nowhere else is looked.
pub const ROOT_ENV: &str = "SAMRR_STEAM_ROOT";

/// The client library to load, in place of the one in the folder Steam is installed in.
pub const CLIENT_ENV: &str = "SAMRR_STEAM_CLIENT";
