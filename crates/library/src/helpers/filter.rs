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
        let is_wanted = filter.kinds.contains(&app.kind)
            && (Some(app.id) == number || app.name.to_lowercase().contains(&query));

        if is_wanted && !app.manageable {
            found.unmanageable += 1;
        }

        if is_wanted && (app.manageable || filter.unmanageable) {
            found.places.push(place);
        }
    }

    found
}
