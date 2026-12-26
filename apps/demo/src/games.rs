//! Games that are made up. None of them exists.

use samrr_fake_steam::{FakeAchievement, FakeApp, FakeDetails, FakeStat, FakeStatValue};

/// The first number of the made-up games, far from those Steam has given out.
const FIRST: u32 = 9_000_010;

/// The names of the games that only fill the library.
const OTHERS: [&str; 22] = [
    "Amber Causeway",
    "Bellwether",
    "Cartographer's Debt",
    "Cobalt Drift",
    "Dust and Dynamo",
    "Echoes of Harrow Bay",
    "Fernweh",
    "Glasshouse Protocol",
    "Hollow Meridian",
    "Inkwell Rebellion",
    "Juniper Station",
    "Kestrel Down",
    "Moss & Marrow",
    "Night Shift at the Observatory",
    "Orchard of Small Machines",
    "Paper Leviathan",
    "Quarry Kings",
    "Saltmarsh Radio",
    "The Last Tram to Verrin",
    "Tidebreaker",
    "Under a Tin Sky",
    "Winterlight Courier",
];

/// The achievements of the game that is shown: what they are called, what they take, and when
/// they were unlocked.
const ACHIEVEMENTS: [(&str, &str, Option<u32>); 22] = [
    (
        "First Light",
        "Light the lantern at the gate",
        Some(1_741_600_000),
    ),
    (
        "Keeper's Oath",
        "Agree to stay until the thaw",
        Some(1_741_610_000),
    ),
    (
        "Oil for the Road",
        "Carry ten flasks of oil at once",
        Some(1_741_900_000),
    ),
    (
        "Well Read",
        "Find every letter in the west wing",
        Some(1_742_300_000),
    ),
    (
        "A Stitch in Time",
        "Mend the coat before the first snow",
        Some(1_742_800_000),
    ),
    (
        "Night Owl",
        "Stay awake for three nights",
        Some(1_743_500_000),
    ),
    ("Company", "Let the dog in", Some(1_744_100_000)),
    ("The Long Stair", "Climb to the bell without a rest", None),
    ("Quiet Hours", "Cross the great hall without a sound", None),
    ("Cartographer", "Draw the whole keep from memory", None),
    (
        "Spare the Wick",
        "Finish a night with an unlit lantern",
        None,
    ),
    ("Bread and Salt", "Share a meal with every guest", None),
    ("Old Friends", "Remember the name of the ferryman", None),
    (
        "What the Cellar Kept",
        "Open the door that has no key",
        None,
    ),
    ("Second Winter", "Come back a year later", None),
    ("Unbroken", "Finish without losing the lantern", None),
    (
        "The Other Keeper",
        "Find out who lit the first lantern",
        None,
    ),
    (
        "Clockwork",
        "Ring the bell at the same time for a week",
        None,
    ),
    ("Weather Eye", "Foretell five storms", None),
    ("Thaw", "See the snow melt", None),
    ("Season Champion", "Finish first in a weekly trial", None),
    (
        "Everything in Its Place",
        "Unlock every other achievement",
        None,
    ),
];

/// Every game of the account.
pub(crate) fn all() -> Vec<FakeApp> {
    let mut games = vec![lantern_keep()];

    for (number, name) in (1..).zip(OTHERS) {
        games.push(small_game(FIRST + number * 10, name).for_systems("windows,linux"));
    }

    games.push(FakeApp::game(FIRST + 1, "Lantern Keep Demo").of_kind("Demo"));
    games.push(FakeApp::game(FIRST + 2, "Lantern Keep Level Editor").of_kind("Tool"));
    games.push(FakeApp::game(FIRST + 3, "Lantern Keep: The Long Night").of_kind("Mod"));
    games.push(FakeApp::game(FIRST + 4, "Somebody Else's Game").not_owned());

    // A game that came to another system later is another app, under the same name.
    games.push(small_game(FIRST + 5, "Saltmarsh Radio").for_systems("macos"));

    games
}

/// Every app that Steam has no picture of, as it is with most of what is no game.
pub(crate) fn without_pictures() -> Vec<FakeApp> {
    vec![
        FakeApp::game(FIRST + 6, "Lantern Keep Dedicated Server").of_kind("Tool"),
        FakeApp::game(FIRST + 7, "Quarry Kings Test Server"),
    ]
}

/// The game that is shown, with something of everything.
fn lantern_keep() -> FakeApp {
    let mut game = FakeApp::game(FIRST, "Lantern Keep")
        .played(1_290, 1_797_000_000)
        .for_systems("windows,macos,linux")
        .about(FakeDetails {
            developer: "Tallow & Wick".to_owned(),
            publisher: "Nightjar Games".to_owned(),
            released: 1_698_000_000,
            genres: vec![25, 23, 28],
            reviews: 94,
        });

    // The further one is down the list, the fewer players have it.
    let mut percentage = 88.4;

    for (name, description, unlocked_at) in ACHIEVEMENTS {
        let id = format!("ACH_{}", name.to_uppercase().replace(['\'', ' '], "_"));
        let mut achievement = FakeAchievement::new(&id, name, description).had_by(percentage);
        achievement.unlocked_at = unlocked_at;
        percentage *= 0.81;

        game.achievements.push(match name {
            "What the Cellar Kept" | "The Other Keeper" => achievement.hidden(),
            "Season Champion" => achievement.protected(),
            _ => achievement,
        });
    }

    game.with_stat(
        FakeStat::new("stat_nights", "Nights kept", FakeStatValue::Integer(17))
            .between(0, 365)
            .increment_only(),
    )
    .with_stat(
        FakeStat::new("stat_lanterns", "Lanterns lit", FakeStatValue::Integer(243))
            .between(0, 100_000),
    )
    .with_stat(
        FakeStat::new("stat_guests", "Guests hosted", FakeStatValue::Integer(9)).between(0, 40),
    )
    .with_stat(FakeStat::new(
        "stat_storms",
        "Storms foretold",
        FakeStatValue::Integer(2),
    ))
    .with_stat(FakeStat::new(
        "stat_distance_km",
        "Distance walked (km)",
        FakeStatValue::Float(38.25),
    ))
    .with_stat(FakeStat::new(
        "stat_oil_l",
        "Oil burned (l)",
        FakeStatValue::Float(12.5),
    ))
    .with_stat(
        FakeStat::new(
            "trial_rank",
            "Weekly trial rank",
            FakeStatValue::Integer(1_482),
        )
        .protected(),
    )
}

/// The achievements of a game that only fills the library: what they are called and what they take.
const FEW: [(&str, &str, &str); 3] = [
    ("ACH_START", "Setting Out", "Begin"),
    ("ACH_HALF", "Halfway There", "Reach the middle"),
    ("ACH_END", "Journey's End", "Finish the story"),
];

/// A game that only fills the library, with a few achievements. How far it was played follows from
/// its number, so that it is another way in each and always the same.
fn small_game(id: u32, name: &str) -> FakeApp {
    let number = (id - FIRST) / 10;
    let game = FakeApp::game(id, name).played(
        number * 613 % 4_000,
        1_796_000_000 - number * 777_777 % 40_000_000,
    );

    (0..)
        .zip(FEW)
        .fold(game, |game, (place, (id, name, takes))| {
            let achievement = FakeAchievement::new(id, name, takes);

            game.with_achievement(if place < number % 4 {
                achievement.unlocked(1_730_000_000)
            } else {
                achievement
            })
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{FIRST, all, without_pictures};

    #[test]
    fn every_game_has_a_number_of_its_own() {
        let games = [all(), without_pictures()].concat();
        let numbers: BTreeSet<_> = games.iter().map(|game| game.id).collect();

        assert_eq!(numbers.len(), games.len());

        // What belongs to the game that is shown, and then the others, ten apart.
        let first: Vec<_> = numbers.iter().copied().take(10).collect();
        assert!(first.iter().copied().take(8).eq(FIRST..FIRST + 8));
        assert_eq!(first[8..], [FIRST + 10, FIRST + 20]);
        assert!(games.iter().all(|game| !game.name.is_empty()));
    }

    #[test]
    fn there_is_something_of_everything_to_see() {
        let games = all();
        let is_there = |id: &str, look: fn(&samrr_fake_steam::FakeAchievement) -> bool| {
            games[0]
                .achievements
                .iter()
                .any(|achievement| achievement.id == id && look(achievement))
        };

        assert!(is_there("ACH_THE_OTHER_KEEPER", |it| it.hidden));
        assert!(is_there("ACH_SEASON_CHAMPION", |it| it.permission != 0));
        assert!(games.iter().any(|game| !game.owned));
        assert_eq!(games[1].achievements.len(), 3);
    }
}
