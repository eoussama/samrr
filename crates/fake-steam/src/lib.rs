//! A Steam that is not there: a client library in C++ and the files around it.
//!
//! [`FakeSteam`] puts a Steam folder together from the [`FakeApp`]s it is given, with the
//! files the real client would have written and a client library that answers for them. The
//! tests hold Samrr to it, and the app can be tried on it without an account.

mod consts;
mod helpers;
mod types;

pub use consts::{ACCOUNT_ID, APP_ID_ENV, STATE_ENV, STEAM_ID, STORE_TIME};
#[cfg(target_os = "linux")]
pub use helpers::children_of;
pub use helpers::{AppInfoVersion, app_info_file, app_info_parts, in_own_process, schema_file};
pub use types::{FakeAchievement, FakeApp, FakeStat, FakeStatValue, FakeSteam};
