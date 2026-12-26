//! Choosing which apps are shown, and in what order.

use std::cmp::Reverse;

use crate::types::{App, AppFilter, AppOrder, Found, Progress};

/// Find those of `apps`, which are in the order of their names, that `filter` lets through.
#[must_use]
pub fn find_apps(apps: &[App], filter: &AppFilter) -> Found {
    let query = filter.query.trim().to_lowercase();
    // Steam gives no app the number zero.
    let number = query.parse().ok().filter(|app_id| *app_id != 0);
    let mut found = Found {
        unknown: number.filter(|app_id| apps.iter().all(|app| app.id != *app_id)),
        ..Found::default()
    };

    for (place, app) in apps.iter().enumerate() {
        // A number is of one app, so it is that one that is meant, whatever it is.
        let is_meant = Some(app.id) == number;
        let is_named = filter.kinds.contains(&app.kind) && app.name.to_lowercase().contains(&query);

        if (is_meant || is_named) && !app.manageable {
            found.unmanageable += 1;
        }

        if is_meant || is_named && (app.manageable || filter.unmanageable) {
            found.places.push(place);
        }
    }

    // Sorting keeps the order by name among those that are alike.
    let activity = |place: usize| apps[place].activity;
    let places = &mut found.places;
    match filter.order {
        AppOrder::Name => {}
        AppOrder::LastPlayed => {
            places.sort_by_key(|place| Reverse(activity(*place).last_played));
        }
        AppOrder::Played => places.sort_by_key(|place| Reverse(activity(*place).minutes)),
        AppOrder::Progress => {
            places.sort_by_key(|place| Reverse(activity(*place).progress.map(Progress::share)));
        }
    }
    places.sort_by_key(|place| !filter.pinned.contains(&apps[*place].id));

    found
}
