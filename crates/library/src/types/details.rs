//! What there is to know about an app.

use serde::{Deserialize, Serialize};

use super::System;

/// What there is to know about an app, as far as the client keeps it on this computer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Details {
    /// Who made it.
    pub developers: Vec<String>,

    /// Who sells it.
    pub publishers: Vec<String>,

    /// When it came out, in seconds since 1970.
    pub released: Option<u32>,

    /// What kind of game it is.
    pub genres: Vec<Genre>,

    /// The systems it is for.
    pub systems: Vec<System>,

    /// How many of a hundred reviews are for it.
    pub reviews: Option<u8>,
}

/// What kind of game an app is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    /// Games of skill and speed.
    Action,

    /// Games of plans.
    Strategy,

    /// Games of roles.
    RolePlaying,

    /// Games for in between.
    Casual,

    /// Games of speed on a track.
    Racing,

    /// Games of sports.
    Sports,

    /// Games of small makers.
    Indie,

    /// Games of stories.
    Adventure,

    /// Games of something real.
    Simulation,

    /// Games of thousands at once.
    MassivelyMultiplayer,

    /// Games that cost nothing.
    FreeToPlay,

    /// Games that are not finished.
    EarlyAccess,
}

impl Genre {
    /// The genre Steam knows by a number, or `None` for one that is not of games.
    #[must_use]
    pub fn from_steam(number: u32) -> Option<Self> {
        match number {
            1 => Some(Self::Action),
            2 => Some(Self::Strategy),
            3 => Some(Self::RolePlaying),
            4 => Some(Self::Casual),
            9 => Some(Self::Racing),
            18 => Some(Self::Sports),
            23 => Some(Self::Indie),
            25 => Some(Self::Adventure),
            28 => Some(Self::Simulation),
            29 => Some(Self::MassivelyMultiplayer),
            37 => Some(Self::FreeToPlay),
            70 => Some(Self::EarlyAccess),
            _ => None,
        }
    }

    /// What the player calls it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Action => "Action",
            Self::Strategy => "Strategy",
            Self::RolePlaying => "RPG",
            Self::Casual => "Casual",
            Self::Racing => "Racing",
            Self::Sports => "Sports",
            Self::Indie => "Indie",
            Self::Adventure => "Adventure",
            Self::Simulation => "Simulation",
            Self::MassivelyMultiplayer => "Massively Multiplayer",
            Self::FreeToPlay => "Free To Play",
            Self::EarlyAccess => "Early Access",
        }
    }
}
