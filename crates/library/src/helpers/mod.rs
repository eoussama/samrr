//! Putting the library together.

mod app_info;
mod artwork;
mod candidates;
mod filter;
mod list;
mod twins;

pub use app_info::AppInfoFile;
pub use artwork::{achievement_icon_url, artwork_url, local_artwork};
pub use filter::filter_apps;
pub use list::{Library, describe_app, list_apps};
