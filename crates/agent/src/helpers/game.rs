//! What an agent does for the game it runs as.

use std::path::Path;
use std::{fs, thread};

use samrr_core::{Achievement, Changes, Game, Stat, StatRules, StatValue};
use samrr_locate::SteamInstall;
use samrr_schema::{
    AchievementDefinition, GameSchema, Limits, StatDefinition, StatKind, read_schema,
};
use samrr_steam::{Session, SteamError};

use crate::consts::{SCHEMA_ATTEMPTS, SCHEMA_INTERVAL, STEAM_TIMEOUT};
use crate::errors::{AgentError, AgentErrorKind};

/// Ask Steam where the player stands with the game.
pub(crate) fn load(session: &Session, install: &SteamInstall) -> Result<Game, AgentError> {
    let app_id = running_app(session)?;

    match session.receive_stats(STEAM_TIMEOUT) {
        // Steam gives the same answer for a game that is not owned and for one that has nothing
        // to give.
        Err(SteamError::NoStats) if session.owns(app_id) => {
            return Err(nothing_to_manage());
        }
        received => received?,
    }

    let schema = wait_for_schema(&install.schema(app_id), app_id, &session.language())?;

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

/// Store changes to the game, and tell where the player then stands. When one is refused, none is
/// stored. What goes against the limits of the game is taken back by Steam and not in there.
pub(crate) fn store(
    session: &Session,
    install: &SteamInstall,
    changes: &Changes,
) -> Result<Game, AgentError> {
    running_app(session)?;
    session.receive_stats(STEAM_TIMEOUT)?;

    change(session, changes).map_err(|error| take_back(session, error))?;

    read_back(session, install)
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
    all_that_fits(session.reset(achievements_too, STEAM_TIMEOUT))
        .map_err(|error| take_back(session, error))?;

    read_back(session, install)
}

/// What came of storing, with what goes against the limits of the game left out. Steam takes that
/// back and stores the rest, which shows in where the player then stands.
fn all_that_fits(stored: Result<(), SteamError>) -> Result<(), AgentError> {
    match stored {
        Err(SteamError::StoreRejected) => Ok(()),
        stored => Ok(stored?),
    }
}

/// Undo what the client changed and did not store, after something failed, and give the error to
/// tell of.
///
/// Steam would store it with whatever is stored next, or by itself once the agent ends. Asking for
/// what it has undoes that.
fn take_back(session: &Session, error: AgentError) -> AgentError {
    match session.receive_stats(STEAM_TIMEOUT) {
        Ok(()) => error,
        Err(_) => AgentError::new(
            AgentErrorKind::Unanswered,
            format!("{error}. What was changed before that may still be stored"),
        ),
    }
}

/// Tell where the player stands after something that is done, whatever Steam says from here on.
fn read_back(session: &Session, install: &SteamInstall) -> Result<Game, AgentError> {
    load(session, install).map_err(|error| {
        AgentError::new(
            AgentErrorKind::Unread,
            format!("this is done in Steam, but where you stand now could not be read: {error}"),
        )
    })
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

    all_that_fits(session.store(STEAM_TIMEOUT))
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

/// Read what the game defines, from a file that Steam may still be writing: it may not be there
/// yet, or only a part of it.
fn wait_for_schema(path: &Path, app_id: u32, language: &str) -> Result<GameSchema, AgentError> {
    let read = || {
        let bytes = fs::read(path).map_err(|_| nothing_to_manage())?;

        Ok(read_schema(&bytes, app_id, language)?)
    };

    for _ in 1..SCHEMA_ATTEMPTS {
        if let Ok(schema) = read() {
            return Ok(schema);
        }

        thread::sleep(SCHEMA_INTERVAL);
    }

    read()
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
            // A game can store what is no number at all, which nothing can be done with.
            StatValue::Float(
                session
                    .float(&definition.id)
                    .filter(|value| value.is_finite())?,
            ),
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
