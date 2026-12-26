//! What the client knows about every app, as it caches it.

use samrr_keyvalues::{Section, Value, write_binary};

use crate::types::FakeApp;

/// The version a file is written in. The client has changed it over the years.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppInfoVersion {
    /// Each app follows a header of 40 bytes.
    V27,

    /// Each header also holds a checksum of what follows it.
    V28,

    /// Keys are written once, in a table at the end.
    V29,
}

/// The bytes of the file that describes `apps`.
///
/// # Panics
///
/// When there is more to write than the file can hold, which no test comes near.
#[must_use]
pub fn app_info_file(version: AppInfoVersion, apps: &[FakeApp]) -> Vec<u8> {
    let mut keys = Vec::new();
    let mut bytes = Vec::new();

    let magic: u32 = match version {
        AppInfoVersion::V27 => 0x0756_4427,
        AppInfoVersion::V28 => 0x0756_4428,
        AppInfoVersion::V29 => 0x0756_4429,
    };

    bytes.extend(magic.to_le_bytes());
    bytes.extend(1_u32.to_le_bytes());

    let table_offset = bytes.len();
    if version == AppInfoVersion::V29 {
        bytes.extend([0; 8]);
    }

    for app in apps {
        let mut body = vec![0; 40];
        if version != AppInfoVersion::V27 {
            body.extend([0; 20]);
        }

        let section = app_section(app);
        if version == AppInfoVersion::V29 {
            write_indexed(&section, &mut keys, &mut body);
        } else {
            body.extend(write_binary(&section));
        }

        bytes.extend(app.id.to_le_bytes());
        bytes.extend(length(&body).to_le_bytes());
        bytes.extend(body);
    }

    bytes.extend(0_u32.to_le_bytes());

    if version == AppInfoVersion::V29 {
        let table = u64::try_from(bytes.len())
            .expect("the file fits")
            .to_le_bytes();
        bytes[table_offset..table_offset + 8].copy_from_slice(&table);
        bytes.extend(length(&keys).to_le_bytes());
        bytes.extend(table_of(&keys));
    }

    bytes
}

/// The files that describe `apps`, by their names, the way the client has split them since the
/// end of 2026. It writes 256 of them, and those with no app in it are left out here.
///
/// # Panics
///
/// When there is more to write than a file can hold, which no test comes near.
#[must_use]
pub fn app_info_parts(apps: &[FakeApp]) -> Vec<(String, Vec<u8>)> {
    (0..=0xFF_u32)
        .filter_map(|part| {
            let mut apps = apps.iter().filter(|app| part_of(app.id) == part).peekable();
            apps.peek()?;

            Some((format!("appinfo_{part:02x}.vdf"), app_info_part(part, apps)))
        })
        .collect()
}

/// One of the files: a header, an index of the apps, the table of keys and the apps.
fn app_info_part<'a>(part: u32, apps: impl Iterator<Item = &'a FakeApp>) -> Vec<u8> {
    let (mut index, mut keys, mut bodies) = (Vec::new(), Vec::new(), Vec::new());
    let mut count = 0_u32;

    for app in apps {
        let mut body = vec![0; 20];
        write_indexed(&app_section(app), &mut keys, &mut body);

        // What the client wants at hand is as long as it likes, and longer for some apps.
        let summary = vec![0xAB; 60 + app.name.len()];

        for number in [app.id, length(&bodies), length(&body), length(&summary)] {
            index.extend(number.to_le_bytes());
        }

        index.extend(summary);
        bodies.extend(body);
        count += 1;
    }

    let table = table_of(&keys);
    let header = [
        0x0756_442A,
        1,
        part,
        256,
        count,
        length(&index),
        length(&keys),
        length(&table),
        length(&bodies),
        // Two checksums, which Samrr does not look at.
        0,
        0,
    ];

    header
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .chain(index)
        .chain(table)
        .chain(bodies)
        .collect()
}

/// How many there are of something, as a file says it.
fn length<T>(things: &[T]) -> u32 {
    u32::try_from(things.len()).expect("the file fits")
}

/// The table of keys, each with the zero byte that ends it.
fn table_of(keys: &[String]) -> Vec<u8> {
    keys.iter().flat_map(|key| key.bytes().chain([0])).collect()
}

/// Which of the files an app is in, which the client takes from its number by mixing it.
fn part_of(app_id: u32) -> u32 {
    let mut mixed = app_id;
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x85EB_CA6B);
    mixed ^= mixed >> 13;
    mixed = mixed.wrapping_mul(0xC2B2_AE35);
    mixed ^= mixed >> 16;

    mixed & 0xFF
}

/// What the client knows about an app.
fn app_section(app: &FakeApp) -> Section {
    let id = i32::try_from(app.id).expect("the number of a fake app is small");

    let mut common = Section::new()
        .with("name", app.name.as_str())
        .with("type", app.kind.as_str())
        .with(
            "small_capsule",
            Section::new().with("english", "capsule_231x87.jpg"),
        )
        .with("gameid", id);

    if !app.systems.is_empty() {
        common.push("oslist", app.systems.as_str());
    }

    if !app.achievements.is_empty() || !app.stats.is_empty() {
        common.push("community_visible_stats", "1");
    }

    if let Some(about) = &app.about {
        let maker = |role: &str, name: &str| Section::new().with("type", role).with("name", name);
        let mut genres = Section::new();

        for (place, genre) in about.genres.iter().enumerate() {
            genres.push(place.to_string(), *genre);
        }

        common.push(
            "associations",
            Section::new()
                .with("0", maker("developer", &about.developer))
                .with("1", maker("publisher", &about.publisher)),
        );
        common.push("steam_release_date", about.released.to_string().as_str());
        common.push("genres", genres);
        common.push("review_percentage", about.reviews);
    }

    Section::new().with(
        "appinfo",
        Section::new().with("appid", id).with("common", common),
    )
}

/// Write a section with each key as its place in a table, which grows with every new key.
fn write_indexed(section: &Section, keys: &mut Vec<String>, bytes: &mut Vec<u8>) {
    for entry in section {
        let place = keys
            .iter()
            .position(|key| *key == entry.key)
            .unwrap_or_else(|| {
                keys.push(entry.key.clone());
                keys.len() - 1
            });

        // A section on its own is written as its type byte, its key and what is left to add.
        let alone = write_binary(&Section::new().with("", entry.value.clone()));

        bytes.push(alone[0]);
        bytes.extend(u32::try_from(place).expect("the table fits").to_le_bytes());

        match &entry.value {
            Value::Section(children) => write_indexed(children, keys, bytes),
            // The value sits between its empty key and the end marker of the section.
            _ => bytes.extend(&alone[2..alone.len() - 1]),
        }
    }

    bytes.push(0x08);
}
