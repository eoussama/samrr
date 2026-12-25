//! Listing what the account owns.

use std::collections::HashSet;

use samrr_library::{App, AppFilter, AppKind, filter_apps};

use super::{connect, print};
use crate::failure::Failure;

/// Print the apps the account owns that hold `search`.
pub(crate) fn games(search: String, all: bool, json: bool) -> Result<(), Failure> {
    let listing = connect(None)?.list_apps()?;

    let kinds = if all {
        HashSet::from(AppKind::ALL)
    } else {
        AppFilter::default().kinds
    };
    let filter = AppFilter {
        query: search,
        kinds,
        unmanageable: all,
    };
    let apps: Vec<&App> = filter_apps(&listing.apps, &filter)
        .into_iter()
        .map(|place| &listing.apps[place])
        .collect();

    let text = if json {
        serde_json::to_string_pretty(&apps)? + "\n"
    } else {
        apps.iter()
            .map(|app| format!("{:>10}  {}\n", app.id, app.name))
            .collect::<Vec<_>>()
            .concat()
    };

    print(&text)?;

    if let Some(warning) = listing.warning {
        eprintln!("Some apps may be missing: {warning}");
    }

    Ok(())
}
