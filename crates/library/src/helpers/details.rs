//! Reading what there is to know about an app.

use samrr_keyvalues::Section;

use super::twins::read_systems;
use crate::types::{Details, Genre};

/// Read them from what the client knows about an app. What it does not say is left out.
pub(super) fn read_details(info: &Section) -> Details {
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
            .text("oslist")
            .map_or_default(|list| read_systems(&list)),
        reviews: number("review_percentage")
            .and_then(|percent| percent.try_into().ok())
            .filter(|percent| (1..=100).contains(percent)),
    }
}
