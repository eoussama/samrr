//! Telling apart the apps that have the same name.

use std::collections::HashMap;

use crate::types::App;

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
            .map(|place| systems.get(&apps[*place].id).and_then(|it| names_of(it)))
            .collect();

        for (place, names) in places.iter().zip(&made_for) {
            let app = &mut apps[*place];
            let is_alone = made_for.iter().filter(|it| *it == names).count() == 1;

            app.told_apart_by = names
                .clone()
                .filter(|_| is_alone)
                .or_else(|| Some(format!("App {}", app.id)));
        }
    }
}

/// The systems of a list, as they are read, or `None` when it has none that is known.
fn names_of(list: &str) -> Option<String> {
    let names: Vec<_> = list
        .split(',')
        .filter_map(|system| match system.trim() {
            "windows" => Some("Windows"),
            "macos" => Some("Mac"),
            "linux" => Some("Linux"),
            _ => None,
        })
        .collect();

    (!names.is_empty()).then(|| names.join(", "))
}
