//! Deciding whether a statistic may be set to what was written.

use crate::errors::StatError;
use crate::types::{Stat, StatValue};

/// Read what was written as a value of `stat`, when the game allows it.
///
/// The value it is at already is always allowed, even when it goes against a limit the game
/// has set since: leaving it alone changes nothing.
///
/// # Errors
///
/// A [`StatError`] that says which rule the value breaks.
pub fn parse_stat(stat: &Stat, written: &str) -> Result<StatValue, StatError> {
    let written = written.trim();

    let value = match stat.value {
        StatValue::Integer(_) => {
            StatValue::Integer(written.parse().map_err(|_| StatError::NotInteger)?)
        }
        StatValue::Float(_) => {
            let number: f32 = written.parse().map_err(|_| StatError::NotNumber)?;

            // These are words a float is read from, and values no statistic is set to.
            if !number.is_finite() {
                return Err(StatError::NotNumber);
            }

            StatValue::Float(number)
        }
    };

    check_stat(stat, value)?;

    Ok(value)
}

/// Whether the game allows `stat` to be set to a value of its own kind.
///
/// # Errors
///
/// A [`StatError`] that says which rule the value breaks.
pub(crate) fn check_stat(stat: &Stat, value: StatValue) -> Result<(), StatError> {
    if value == stat.value {
        return Ok(());
    }

    let rules = stat.rules;
    let from = stat.value;

    if rules.protected {
        return Err(StatError::Protected);
    }

    if let Some(min) = rules.min.filter(|min| number(value) < number(*min)) {
        return Err(StatError::TooLow { min });
    }

    if let Some(max) = rules.max.filter(|max| number(value) > number(*max)) {
        return Err(StatError::TooHigh { max });
    }

    if rules.increment_only && number(value) < number(from) {
        return Err(StatError::OnlyGrows { from });
    }

    let distance = (number(value) - number(from)).abs();

    if let Some(max_change) = rules.max_change.filter(|change| distance > number(*change)) {
        return Err(StatError::TooFar { max_change, from });
    }

    Ok(())
}

/// A value as a number that holds either kind exactly.
fn number(value: StatValue) -> f64 {
    match value {
        StatValue::Integer(value) => f64::from(value),
        StatValue::Float(value) => f64::from(value),
    }
}
