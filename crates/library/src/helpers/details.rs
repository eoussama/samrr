//! Reading what there is to know about an app.

use samrr_keyvalues::{Section, Value};

use super::list::{Library, app_info};
use crate::types::{Account, Details, Genre, System};

/// Tell what there is to know about an app the account owns, or `None` when it does not own it.
///
/// What the client does not say is left out.
#[must_use]
pub fn app_details<A: Account>(library: &Library<'_, A>, app_id: u32) -> Option<Details> {
    if !library.account.owns(app_id) {
        return None;
    }

    Some(app_info(library.install, app_id).map_or_default(|info| read_details(&info)))
}

/// Read them from what the client knows about an app.
fn read_details(info: &Section) -> Details {
    let empty = Section::new();
    let common = info.section("common").unwrap_or(&empty);
    let number = |key| -> Option<u32> { common.text(key)?.parse().ok() };
    let time = |key| number(key).filter(|time| *time > 0);

    let makers = |role: &str| {
        let named: Vec<_> = common
            .section("associations")
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.value.as_section())
            .filter(|maker| maker.text("type").as_deref() == Some(role))
            .filter_map(|maker| maker.text("name"))
            .collect();

        if named.is_empty() {
            // Older entries only have one, in another place.
            info.section("extended")
                .and_then(|extended| extended.text(role))
                .into_iter()
                .collect()
        } else {
            named
        }
    };

    Details {
        developers: makers("developer"),
        publishers: makers("publisher"),
        // It may have been sold elsewhere before.
        released: time("original_release_date").or_else(|| time("steam_release_date")),
        genres: common
            .section("genres")
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.value.to_text()?.parse().ok())
            .filter_map(Genre::from_steam)
            .collect(),
        systems: common
            .get("oslist")
            .and_then(Value::to_text)
            .map_or_default(|list| list.split(',').filter_map(System::from_steam).collect()),
        reviews: number("review_percentage")
            .and_then(|percent| percent.try_into().ok())
            .filter(|percent| (1..=100).contains(percent)),
    }
}
