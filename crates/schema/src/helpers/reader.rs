//! Reading a schema.

use samrr_keyvalues::{Section, Value, read_binary};

use super::localize::localized;
use crate::errors::SchemaError;
use crate::types::{
    AchievementDefinition, GameSchema, Limits, Permission, StatDefinition, StatKind,
};

/// What a node of the schema defines.
enum NodeKind {
    /// A statistic that is a whole number.
    Integer,

    /// A statistic with a fraction.
    Float,

    /// A statistic that is a rate over time.
    AverageRate,

    /// A run of achievements, each a bit of one number.
    Achievements,
}

/// Read what a game defines from the bytes of its schema, with its texts in `language`.
///
/// The language is the one Steam names, such as `english` or `french`. A node of a kind that
/// is not known is passed over, so that a kind Steam adds later hides itself and nothing else.
///
/// # Errors
///
/// A [`SchemaError`] when the file is damaged, or holds nothing about the game.
pub fn read_schema(bytes: &[u8], app_id: u32, language: &str) -> Result<GameSchema, SchemaError> {
    let file = read_binary(bytes)?;
    let game = file
        .section(&app_id.to_string())
        .ok_or(SchemaError::MissingGame { app_id })?;

    let mut schema = GameSchema {
        name: game
            .get("gamename")
            .and_then(Value::to_text)
            .filter(|name| !name.is_empty()),
        ..GameSchema::default()
    };

    let nodes = game.section("stats").into_iter().flatten();

    for node in nodes.filter_map(|entry| entry.value.as_section()) {
        let kind = match kind_of(node) {
            Some(NodeKind::Integer) => StatKind::Integer(limits(node, Value::to_i32)),
            Some(NodeKind::Float) => StatKind::Float(limits(node, finite)),
            Some(NodeKind::AverageRate) => StatKind::AverageRate(limits(node, finite)),
            Some(NodeKind::Achievements) => {
                schema.achievements.extend(achievements(node, language));
                continue;
            }
            None => continue,
        };

        schema.stats.extend(stat(node, kind, language));
    }

    Ok(schema)
}

/// What a node defines, or `None` for a kind that is not known.
///
/// Newer schemas name the kind in `type`, and give its number in `type_int`. Older ones give
/// the number in `type`, as an integer or as a text.
fn kind_of(node: &Section) -> Option<NodeKind> {
    let named = node.get("type").and_then(Value::as_str).and_then(|name| {
        match name.to_ascii_uppercase().as_str() {
            "INT" | "INTEGER" => Some(NodeKind::Integer),
            "FLOAT" => Some(NodeKind::Float),
            "AVGRATE" | "AVERAGERATE" => Some(NodeKind::AverageRate),
            "ACHIEVEMENTS" | "GROUPACHIEVEMENTS" => Some(NodeKind::Achievements),
            _ => None,
        }
    });

    named.or_else(|| {
        let number = ["type_int", "type"]
            .iter()
            .find_map(|key| node.get(key)?.to_i32());

        match number? {
            1 => Some(NodeKind::Integer),
            2 => Some(NodeKind::Float),
            3 => Some(NodeKind::AverageRate),
            4 | 5 => Some(NodeKind::Achievements),
            _ => None,
        }
    })
}

/// The statistic a node defines, or `None` when it has no id to ask Steam for.
fn stat(node: &Section, kind: StatKind, language: &str) -> Option<StatDefinition> {
    let id = id_of(node)?;

    Some(StatDefinition {
        name: localized(node.section("display"), "name", language).unwrap_or_else(|| id.clone()),
        id,
        kind,
        increment_only: flag(node, "incrementonly"),
        permission: permission(node),
    })
}

/// The achievements a node defines, one for each of its bits that has an id.
fn achievements<'a>(
    node: &'a Section,
    language: &'a str,
) -> impl Iterator<Item = AchievementDefinition> + 'a {
    node.get_all("bits")
        .filter_map(Value::as_section)
        .flatten()
        .filter_map(|entry| entry.value.as_section())
        .filter_map(move |bit| achievement(bit, language))
}

/// The achievement a bit defines, or `None` when it has no id to ask Steam for.
fn achievement(bit: &Section, language: &str) -> Option<AchievementDefinition> {
    let id = id_of(bit)?;
    let display = bit.section("display");
    let icon = file_name(display, "icon");

    Some(AchievementDefinition {
        name: localized(display, "name", language).unwrap_or_else(|| id.clone()),
        description: localized(display, "desc", language).unwrap_or_default(),
        hidden: display.is_some_and(|display| flag(display, "hidden")),
        icon_locked: file_name(display, "icon_gray").or_else(|| icon.clone()),
        icon,
        permission: permission(bit),
        id,
    })
}

/// The id a node or a bit has, unless it is empty.
fn id_of(section: &Section) -> Option<String> {
    section.get("name")?.to_text().filter(|id| !id.is_empty())
}

/// The file name `display` holds under `key`, unless it is empty.
fn file_name(display: Option<&Section>, key: &str) -> Option<String> {
    display?.get(key)?.to_text().filter(|name| !name.is_empty())
}

/// Whether `section` holds a yes under `key`.
fn flag(section: &Section, key: &str) -> bool {
    section.get(key).and_then(Value::to_bool).unwrap_or(false)
}

/// Who may change what `section` defines.
fn permission(section: &Section) -> Permission {
    Permission(
        section
            .get("permission")
            .and_then(Value::to_i32)
            .unwrap_or(0),
    )
}

/// What a statistic may be set to, each limit read with `read`.
///
/// A change of zero at most would freeze the statistic: it is how a schema says no limit.
fn limits<T: Default + PartialEq>(node: &Section, read: fn(&Value) -> Option<T>) -> Limits<T> {
    let limit = |key| node.get(key).and_then(read);

    Limits {
        min: limit("min"),
        max: limit("max"),
        max_change: limit("maxchange").filter(|change| *change != T::default()),
        default: limit("default").unwrap_or_default(),
    }
}

/// A value read as a number with a fraction, unless it is infinite or not a number at all.
fn finite(value: &Value) -> Option<f32> {
    value.to_f32().filter(|number| number.is_finite())
}
