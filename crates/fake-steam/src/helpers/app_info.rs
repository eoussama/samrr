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
        bytes.extend(
            u32::try_from(body.len())
                .expect("an app fits")
                .to_le_bytes(),
        );
        bytes.extend(body);
    }

    bytes.extend(0_u32.to_le_bytes());

    if version == AppInfoVersion::V29 {
        let table = u64::try_from(bytes.len())
            .expect("the file fits")
            .to_le_bytes();
        bytes[table_offset..table_offset + 8].copy_from_slice(&table);
        bytes.extend(
            u32::try_from(keys.len())
                .expect("the keys fit")
                .to_le_bytes(),
        );

        for key in keys {
            bytes.extend(key.as_bytes());
            bytes.push(0);
        }
    }

    bytes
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

    if !app.achievements.is_empty() || !app.stats.is_empty() {
        common.push("community_visible_stats", "1");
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
