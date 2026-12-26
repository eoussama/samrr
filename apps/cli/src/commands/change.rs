//! Changing where the player stands with a game.

use samrr_agent::Agent;
use samrr_core::Editor;

use super::show::game_text;
use super::{connect, print};
use crate::arguments::Which;
use crate::failure::Failure;

/// Unlock or lock achievements of a game. Locking one loses the date it was unlocked for good, so
/// that is done only when told to be `sure`.
pub(crate) fn change(which: &Which, unlocked: bool, sure: bool) -> Result<(), Failure> {
    let mut agent = connect(Some(which.app_id))?;
    let mut editor = Editor::new(agent.load()?);

    if which.all {
        let protected = editor.set_all_unlocked(0..editor.game().achievements.len(), unlocked);

        if protected > 0 {
            eprintln!("Left out {protected} that only the game's own servers can change.");
        }
    }

    for id in &which.ids {
        let achievements = &editor.game().achievements;
        let place = achievements
            .iter()
            .position(|achievement| achievement.id == *id)
            .ok_or_else(|| Failure::new(format!("this game has no achievement {id}")))?;

        editor
            .set_unlocked(place, unlocked)
            .map_err(|error| Failure::new(format!("{id}: {error}")))?;
    }

    store_when_sure(&mut agent, &editor, sure)
}

/// Store what was changed. When that loses the date an achievement was unlocked, do it only when
/// told to be `sure`.
pub(super) fn store_when_sure(
    agent: &mut Agent,
    editor: &Editor,
    sure: bool,
) -> Result<(), Failure> {
    let locks = editor.lock_count();

    if locks > 0 && !sure {
        let what = if locks == 1 {
            "achievement"
        } else {
            "achievements"
        };

        return Err(Failure::new(format!(
            "this loses the unlock date of {locks} {what} for good; add --yes to go through with it",
        )));
    }

    store(agent, editor)
}

/// Set a statistic of a game.
pub(crate) fn set_stat(app_id: u32, id: &str, value: &str) -> Result<(), Failure> {
    let mut agent = connect(Some(app_id))?;
    let mut editor = Editor::new(agent.load()?);

    let stats = &editor.game().stats;
    let place = stats
        .iter()
        .position(|stat| stat.id == id)
        .ok_or_else(|| Failure::new(format!("this game has no statistic {id}")))?;

    editor
        .set_stat(place, value)
        .map_err(|error| Failure::new(format!("{id} {error}")))?;

    store(&mut agent, &editor)
}

/// Set every statistic of a game back to where it started, and lock its achievements too when
/// told so.
pub(crate) fn reset(app_id: u32, achievements_too: bool, sure: bool) -> Result<(), Failure> {
    if !sure {
        return Err(Failure::new(
            "a reset cannot be undone; add --yes to go through with it",
        ));
    }

    print(&game_text(&connect(Some(app_id))?.reset(achievements_too)?))
}

/// Store what was changed, and print where the player then stands.
fn store(agent: &mut Agent, editor: &Editor) -> Result<(), Failure> {
    let changes = editor.changes();

    if changes.is_empty() {
        return print("There is nothing to change.\n");
    }

    let all = changes.len();
    let outcome = agent.store(changes)?;
    let taken_back = outcome.taken_back.len();
    let count = all - taken_back;
    let what = if count == 1 { "change" } else { "changes" };

    print(&format!(
        "{}\nStored {count} {what}.\n",
        game_text(&outcome.game)
    ))?;

    if taken_back > 0 {
        return Err(Failure::new(format!(
            "Steam took back {taken_back} of what was changed, as it goes against the limits the game \
             sets",
        )));
    }

    Ok(())
}
