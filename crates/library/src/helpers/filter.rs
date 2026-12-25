//! Choosing which apps are shown.

use crate::types::{App, AppFilter};

/// The places in `apps` of those `filter` lets through, in the same order.
#[must_use]
pub fn filter_apps(apps: &[App], filter: &AppFilter) -> Vec<usize> {
    let query = filter.query.trim().to_lowercase();
    let app_id = query.parse::<u32>().ok();

    apps.iter()
        .enumerate()
        .filter(|(_, app)| filter.kinds.contains(&app.kind))
        .filter(|(_, app)| app.manageable || filter.unmanageable)
        .filter(|(_, app)| Some(app.id) == app_id || app.name.to_lowercase().contains(&query))
        .map(|(place, _)| place)
        .collect()
}
