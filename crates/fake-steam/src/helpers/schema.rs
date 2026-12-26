//! The schema of an app, as the client caches it.

use samrr_keyvalues::{Section, write_binary};

use crate::types::{FakeAchievement, FakeApp, FakeStat, FakeStatValue};

/// The bytes of the schema of an app.
#[must_use]
pub fn schema_file(app: &FakeApp) -> Vec<u8> {
    let mut stats = Section::new();

    // One number holds 32 achievements, each a bit of it.
    for (index, achievements) in app.achievements.chunks(32).enumerate() {
        stats.push((index + 1).to_string(), achievements_node(achievements));
    }

    for (index, stat) in app.stats.iter().enumerate() {
        stats.push((index + 1001).to_string(), stat_node(stat));
    }

    let game = Section::new()
        .with("gamename", app.name.as_str())
        .with("version", "1")
        .with("stats", stats);

    write_binary(&Section::new().with(app.id.to_string(), game))
}

/// The bytes of where the player stands with an app, as the client caches them.
#[must_use]
pub fn player_file(app: &FakeApp) -> Vec<u8> {
    let mut cache = Section::new().with("crc", 7).with("PendingChanges", 0);

    for (index, achievements) in app.achievements.chunks(32).enumerate() {
        let bits = (0..).zip(achievements);
        let unlocked = bits.filter(|(_, it)| it.unlocked_at.is_some());
        let data = unlocked.fold(0, |data, (bit, _)| data | 1 << bit);

        cache.push((index + 1).to_string(), Section::new().with("data", data));
    }

    write_binary(&Section::new().with("cache", cache))
}

/// The node of up to 32 achievements.
fn achievements_node(achievements: &[FakeAchievement]) -> Section {
    let mut bits = Section::new();

    for (index, achievement) in achievements.iter().enumerate() {
        let icon = achievement.id.to_lowercase();
        let display = Section::new()
            .with(
                "name",
                Section::new().with("english", achievement.name.as_str()),
            )
            .with(
                "desc",
                Section::new().with("english", achievement.description.as_str()),
            )
            .with("hidden", if achievement.hidden { "1" } else { "0" })
            .with("icon", format!("{icon}.jpg"))
            .with("icon_gray", format!("{icon}_locked.jpg"));

        bits.push(
            index.to_string(),
            Section::new()
                .with("name", achievement.id.as_str())
                .with("bit", index.to_string())
                .with("permission", achievement.permission.to_string())
                .with("display", display),
        );
    }

    Section::new()
        .with("bits", bits)
        .with("type", "ACHIEVEMENTS")
        .with("type_int", "4")
}

/// The node of a statistic.
fn stat_node(stat: &FakeStat) -> Section {
    let (kind, number) = match stat.value {
        FakeStatValue::Integer(_) => ("INT", "1"),
        FakeStatValue::Float(_) => ("FLOAT", "2"),
    };

    let mut node = Section::new()
        .with("type", kind)
        .with("type_int", number)
        .with("name", stat.id.as_str())
        .with("display", Section::new().with("name", stat.name.as_str()))
        .with("incrementonly", if stat.increment_only { "1" } else { "0" })
        .with("permission", stat.permission.to_string())
        .with("default", "0");

    for (key, limit) in [
        ("min", stat.min),
        ("max", stat.max),
        ("maxchange", stat.max_change),
    ] {
        if let Some(limit) = limit {
            node.push(key, limit.to_string());
        }
    }

    node
}
