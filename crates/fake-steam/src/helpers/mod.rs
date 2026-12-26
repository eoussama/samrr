//! Putting the files of a fake Steam together, and running a test against it.

mod app_info;
mod process;
mod schema;

pub use app_info::{AppInfoVersion, app_info_file, app_info_parts};
pub use process::in_own_process;
pub use schema::{player_file, schema_file};
