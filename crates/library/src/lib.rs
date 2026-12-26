//! What the account owns in Steam: each app with its name, its kind and its artwork.
//!
//! Steam has no interface that lists what an account owns, only one that says whether it owns
//! a given app. The apps to ask about come from the files the client keeps on this computer:
//! [`list_apps`] goes through every app the client ever met and keeps those that are owned.
//! No list is fetched from anywhere else.

mod consts;
mod errors;
mod helpers;
mod types;

pub use errors::AppInfoError;
pub use helpers::{
    AppInfoFile, Library, achievement_icon_url, app_details, describe_app, find_apps, list_apps,
    local_artwork,
};
pub use types::{
    Account, Activity, App, AppFilter, AppKind, AppList, AppOrder, Artwork, Details, Difference,
    Found, Genre, Progress, System,
};
