//! Counting what is unlocked.

use samrr_keyvalues::{Section, Value, read_binary};

use super::reader::{NodeKind, kind_of};
use crate::errors::SchemaError;

/// How many achievements of a game are unlocked, and how many there are, from the bytes of its
/// schema and of the file the client caches for a player.
///
/// A run of achievements is one number there, by the name of its node, with a bit for each that is
/// unlocked. A number that is missing has none.
///
/// # Errors
///
/// A [`SchemaError`] when one of the files is damaged, or holds nothing about the game.
pub fn count_achievements(
    schema: &[u8],
    player: &[u8],
    app_id: u32,
) -> Result<(u32, u32), SchemaError> {
    let missing = SchemaError::MissingGame { app_id };
    let (schema, player) = (read_binary(schema)?, read_binary(player)?);
    let game = schema.section(&app_id.to_string()).ok_or(missing.clone())?;
    let player = player.section("cache").ok_or(missing)?;
    let (mut unlocked, mut all) = (0, 0);

    for node in game.section("stats").into_iter().flatten() {
        let Some(run) = node
            .value
            .as_section()
            .filter(|run| matches!(kind_of(run), Some(NodeKind::Achievements)))
        else {
            continue;
        };
        let data = player.section(&node.key).and_then(|it| it.get("data"));
        let data = data.and_then(Value::to_i32).unwrap_or(0);

        for bit in places(run) {
            all += 1;
            unlocked += u32::from(bit < i32::BITS && data >> bit & 1 == 1);
        }
    }

    Ok((unlocked, all))
}

/// The bit of each achievement of a run that has an id.
fn places(run: &Section) -> impl Iterator<Item = u32> + '_ {
    run.get_all("bits")
        .filter_map(Value::as_section)
        .flatten()
        .filter(|bit| {
            let achievement = bit.value.as_section();

            achievement.is_some_and(|it| it.text("name").is_some())
        })
        .filter_map(|bit| bit.key.parse().ok())
}
