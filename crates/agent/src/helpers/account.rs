//! The account the library belongs to.

use samrr_library::Account;
use samrr_steam::Session;

/// The account that is signed in to Steam, as the library asks about it.
#[derive(Debug)]
pub(crate) struct SteamAccount<'a>(pub(crate) &'a Session);

impl Account for SteamAccount<'_> {
    fn owns(&self, app_id: u32) -> bool {
        self.0.owns(app_id)
    }

    fn app_data(&self, app_id: u32, key: &str) -> Option<String> {
        self.0.app_data(app_id, key)
    }
}
