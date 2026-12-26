//! Telling apart the apps that have the same name.

use std::collections::HashMap;

use crate::types::{App, Difference, System};

/// Say of each app that shares its name with another what tells it from that one: the systems it
/// is for, or its number when they are for the same.
///
/// A game that came to another system later is a second app now and then, and whoever owns it owns
/// both.
pub(crate) fn tell_apart(apps: &mut [App], systems: &HashMap<u32, String>) {
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();

    for (place, app) in apps.iter().enumerate() {
        named
            .entry(app.name.to_lowercase())
            .or_default()
            .push(place);
    }

    for places in named.into_values().filter(|places| places.len() > 1) {
        let made_for: Vec<_> = places
            .iter()
            .map(|place| {
                systems
                    .get(&apps[*place].id)
                    .map_or_else(Vec::new, |list| read_systems(list))
            })
            .collect();

        for (place, it) in places.iter().zip(&made_for) {
            let is_alone = made_for.iter().filter(|other| *other == it).count() == 1;

            apps[*place].told_apart_by = Some(if is_alone && !it.is_empty() {
                Difference::Systems(it.clone())
            } else {
                Difference::Number
            });
        }
    }
}

/// The systems of a list with commas between them, but for those that are not known.
pub(super) fn read_systems(list: &str) -> Vec<System> {
    list.split(',')
        .filter_map(|name| System::from_steam(name.trim()))
        .collect()
}
