//! Where Steam is installed on this computer, and where it keeps what Samrr reads.
//!
//! [`find_install`] looks in the places each platform installs Steam in, and gives a
//! [`SteamInstall`] that knows the way to the client library and to the files beside it.

mod consts;
mod errors;
mod helpers;
mod types;

pub use consts::{CLIENT_ENV, ROOT_ENV};
pub use errors::LocateError;
pub use helpers::{candidate_roots, find_install, first_install};
pub use types::SteamInstall;
