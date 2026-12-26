//! Listing what the account owns.

use std::collections::BTreeSet;

use samrr_library::{App, AppFilter, AppKind, AppOrder, find_apps};

use super::{connect, harmless, json, print};
use crate::arguments::Order;
use crate::failure::Failure;

/// Print the apps the account owns that hold `search`.
pub(crate) fn games(search: String, all: bool, order: Order, as_json: bool) -> Result<(), Failure> {
    let listing = connect(None)?.list_apps()?;

    let kinds = if all {
        BTreeSet::from(AppKind::ALL)
    } else {
        AppFilter::default().kinds
    };
    let filter = AppFilter {
        query: search,
        kinds,
        unmanageable: all,
        order: match order {
            Order::Name => AppOrder::Name,
            Order::LastPlayed => AppOrder::LastPlayed,
            Order::Played => AppOrder::Played,
            Order::Progress => AppOrder::Progress,
        },
        pinned: BTreeSet::new(),
    };
    let apps: Vec<&App> = find_apps(&listing.apps, &filter)
        .places
        .into_iter()
        .map(|place| &listing.apps[place])
        .collect();

    let text = if as_json {
        json(&apps)?
    } else {
        apps.iter()
            .map(|app| format!("{:>10}  {}\n", app.id, app.name))
            .collect::<Vec<_>>()
            .concat()
    };

    print(&text)?;

    if let Some(warning) = listing.warning {
        eprintln!("Some apps may be missing: {}", harmless(&warning));
    }

    Ok(())
}
