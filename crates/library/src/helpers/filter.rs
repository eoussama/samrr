//! Choosing which apps are shown.

use crate::types::{App, AppFilter, Found};

/// Find those of `apps` that `filter` lets through.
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

    found
}
