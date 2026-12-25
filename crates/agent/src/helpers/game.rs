//! What an agent does for the game it runs as.

use std::path::Path;
use std::{fs, io, thread};

use samrr_core::{Achievement, Changes, Game, Stat, StatRules, StatValue};
use samrr_locate::SteamInstall;
use samrr_schema::{AchievementDefinition, Limits, StatDefinition, StatKind, read_schema};
use samrr_steam::Session;

use crate::consts::{SCHEMA_ATTEMPTS, SCHEMA_INTERVAL, STEAM_TIMEOUT};
use crate::errors::{AgentError, AgentErrorKind};

/// Ask Steam where the player stands with the game.
pub(crate) fn load(session: &Session, install: &SteamInstall) -> Result<Game, AgentError> {
    let app_id = running_app(session)?;

    if let Err(error) = session.receive_stats(STEAM_TIMEOUT) {
        let error = AgentError::from(error);

        // Steam gives the same answer for a game that is not owned and for one that has
        // nothing to give.
        return Err(
            if error.kind == AgentErrorKind::NotOwned && session.owns(app_id) {
                nothing_to_manage()
            } else {
                error
            },
        );
    }

    let schema = wait_for_file(&install.schema(app_id)).map_err(|_| nothing_to_manage())?;
    let schema = read_schema(&schema, app_id, &session.language())?;

    // What Steam does not know, although the schema defines it, is left out.
    let game = Game {
        achievements: schema
            .achievements
            .into_iter()
            .filter_map(|definition| achievement(session, definition))
            .collect(),
        stats: schema
            .stats
            .into_iter()
            .filter_map(|definition| stat(session, definition))
            .collect(),
    };

    if game.achievements.is_empty() && game.stats.is_empty() {
        return Err(nothing_to_manage());
    }

    Ok(game)
}

/// Store changes to the game, all of them or none, and tell where the player then stands.
pub(crate) fn store(
    session: &Session,
    install: &SteamInstall,
    changes: &Changes,
) -> Result<Game, AgentError> {
    running_app(session)?;
    session.receive_stats(STEAM_TIMEOUT)?;

    if let Err(error) = change(session, changes) {
        // Steam stores what was changed before the one that failed with the next store, or by
        // itself once the agent ends. Asking for what it has undoes that. The first error is
        // the one to tell of.
        let _ = session.receive_stats(STEAM_TIMEOUT);

        return Err(error);
    }

    load(session, install)
}

/// Set the statistics of the game back to where they started, lock its achievements too when
/// told so, and tell where the player then stands.
pub(crate) fn reset(
    session: &Session,
    install: &SteamInstall,
    achievements_too: bool,
) -> Result<Game, AgentError> {
    running_app(session)?;
    session.receive_stats(STEAM_TIMEOUT)?;
    session.reset(achievements_too, STEAM_TIMEOUT)?;

    load(session, install)
}

/// Make each change, then store them together.
fn change(session: &Session, changes: &Changes) -> Result<(), AgentError> {
    for change in &changes.achievements {
        session.set_achievement(&change.id, change.unlocked)?;
    }

    for change in &changes.stats {
        match change.value {
            StatValue::Integer(value) => session.set_integer(&change.id, value)?,
            StatValue::Float(value) => session.set_float(&change.id, value)?,
        }
    }

    Ok(session.store(STEAM_TIMEOUT)?)
}

/// The app the agent runs as. One that was started for the library runs as none.
fn running_app(session: &Session) -> Result<u32, AgentError> {
    session
        .app_id()
        .ok_or_else(|| AgentError::new(AgentErrorKind::Other, "this agent does not run as a game"))
}

/// The error for a game that has nothing to change.
fn nothing_to_manage() -> AgentError {
    AgentError::new(
        AgentErrorKind::NothingToManage,
        "this game has no achievements and no statistics",
    )
}

/// Read a file that Steam may still be writing.
fn wait_for_file(path: &Path) -> io::Result<Vec<u8>> {
    for _ in 1..SCHEMA_ATTEMPTS {
        match fs::read(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => thread::sleep(SCHEMA_INTERVAL),
            read => return read,
        }
    }

    fs::read(path)
}

/// Where the player stands with an achievement, or `None` when Steam does not know it.
fn achievement(session: &Session, definition: AchievementDefinition) -> Option<Achievement> {
    let state = session.achievement(&definition.id)?;

    Some(Achievement {
        protected: definition.is_protected(),
        id: definition.id,
        name: definition.name,
        description: definition.description,
        hidden: definition.hidden,
        unlocked: state.unlocked,
        unlocked_at: state.unlocked_at,
        icon: definition.icon,
        icon_locked: definition.icon_locked,
    })
}

/// What a statistic is at, or `None` when Steam does not know it.
fn stat(session: &Session, definition: StatDefinition) -> Option<Stat> {
    let (value, limits) = match definition.kind {
        StatKind::Integer(limits) => (
            StatValue::Integer(session.integer(&definition.id)?),
            rules(limits, StatValue::Integer),
        ),
        StatKind::Float(limits) | StatKind::AverageRate(limits) => (
            StatValue::Float(session.float(&definition.id)?),
            rules(limits, StatValue::Float),
        ),
    };

    Some(Stat {
        value,
        rules: StatRules {
            increment_only: definition.increment_only,
            protected: definition.is_protected(),
            ..limits
        },
        id: definition.id,
        name: definition.name,
    })
}

/// The limits of a statistic, as values of its kind.
fn rules<T>(limits: Limits<T>, value: fn(T) -> StatValue) -> StatRules {
    StatRules {
        min: limits.min.map(value),
        max: limits.max.map(value),
        max_change: limits.max_change.map(value),
        ..StatRules::default()
    }
}
