//! The Steam client, loaded from where it is installed and called through its own interfaces.
//!
//! Nothing of Valve's comes with Samrr. The client the player already runs has a library that
//! games talk to it through, and [`Session`] loads that library and talks to it the same way:
//! as one app, for the account that is signed in.
//!
//! Everything unsafe is in here. The `abi` module says how the library lays its interfaces
//! out, and [`Session`] is the only thing that calls them.

#[cfg(not(target_pointer_width = "64"))]
compile_error!("Samrr loads the 64-bit Steam client library, so it has to be 64-bit itself");

mod abi;
mod consts;
mod errors;
mod helpers;
mod session;
mod types;

pub use consts::{APP_ID_ENV, DEFAULT_LANGUAGE};
pub use errors::SteamError;
pub use session::Session;
pub use types::{AchievementState, SteamId};
