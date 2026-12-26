//! Putting the library together.

mod activity;
mod app_info;
mod artwork;
mod candidates;
mod details;
mod filter;
mod list;
mod twins;

pub use app_info::AppInfoFile;
pub use artwork::{achievement_icon_url, local_artwork};
pub use filter::find_apps;
pub use list::{Library, app_name, describe_app, list_apps};
