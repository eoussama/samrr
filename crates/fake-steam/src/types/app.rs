//! An app of a fake Steam.

/// An app: a game, a demo, or anything else Steam lists.
#[derive(Debug, Clone, Default)]
pub struct FakeApp {
    /// The number Steam knows it by.
    pub id: u32,

    /// What the player reads.
    pub name: String,

    /// The kind Steam files it under, such as `game` or `demo`.
    pub kind: String,

    /// The systems it is for, with commas between them, or nothing when Steam does not say.
    pub systems: String,

    /// Whether the account owns it.
    pub owned: bool,

    /// What there is to know about it, when there is something.
    pub about: Option<FakeDetails>,

    /// For how many minutes it was played, and when last, when it was.
    pub played: Option<(u32, u32)>,

    /// The achievements it defines.
    pub achievements: Vec<FakeAchievement>,

    /// The statistics it defines.
    pub stats: Vec<FakeStat>,
}

impl FakeApp {
    /// A game the account owns, which defines nothing yet.
    #[must_use]
    pub fn game(id: u32, name: &str) -> Self {
        Self {
            id,
            name: name.into(),
            kind: "game".into(),
            owned: true,
            ..Self::default()
        }
    }

    /// The same app, filed under another kind.
    #[must_use]
    pub fn of_kind(self, kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..self
        }
    }

    /// The same app, for some systems only.
    #[must_use]
    pub fn for_systems(self, systems: &str) -> Self {
        Self {
            systems: systems.into(),
            ..self
        }
    }

    /// The same app, which the account does not own.
    #[must_use]
    pub fn not_owned(self) -> Self {
        Self {
            owned: false,
            ..self
        }
    }

    /// The same app, with something to know about it.
    #[must_use]
    pub fn about(self, about: FakeDetails) -> Self {
        Self {
            about: Some(about),
            ..self
        }
    }

    /// The same app, played for some minutes and at a time for the last time.
    #[must_use]
    pub fn played(self, minutes: u32, last: u32) -> Self {
        Self {
            played: Some((minutes, last)),
            ..self
        }
    }

    /// The same app with one more achievement.
    #[must_use]
    pub fn with_achievement(mut self, achievement: FakeAchievement) -> Self {
        self.achievements.push(achievement);
        self
    }

    /// The same app with one more statistic.
    #[must_use]
    pub fn with_stat(mut self, stat: FakeStat) -> Self {
        self.stats.push(stat);
        self
    }
}

/// What there is to know about a fake app.
#[derive(Debug, Clone, Default)]
pub struct FakeDetails {
    /// Who made it.
    pub developer: String,

    /// Who sells it.
    pub publisher: String,

    /// When it came out, in seconds since 1970.
    pub released: u32,

    /// The numbers Steam knows its genres by.
    pub genres: Vec<i32>,

    /// How many of a hundred reviews are for it.
    pub reviews: i32,
}

/// An achievement of a fake app.
#[derive(Debug, Clone, Default)]
pub struct FakeAchievement {
    /// The name the game knows it by.
    pub id: String,

    /// What the player reads.
    pub name: String,

    /// What it takes.
    pub description: String,

    /// Whether its description is kept from the player until it is unlocked.
    pub hidden: bool,

    /// Who may change it.
    pub permission: i32,

    /// When it was unlocked, or `None` while it is locked.
    pub unlocked_at: Option<u32>,

    /// How many of a hundred players have it, when Steam says so.
    pub percentage: Option<f32>,
}

impl FakeAchievement {
    /// A locked achievement that the player may unlock.
    #[must_use]
    pub fn new(id: &str, name: &str, description: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: description.into(),
            ..Self::default()
        }
    }

    /// The same achievement, unlocked at a time.
    #[must_use]
    pub fn unlocked(self, time: u32) -> Self {
        Self {
            unlocked_at: Some(time),
            ..self
        }
    }

    /// The same achievement, which so many of a hundred players have.
    #[must_use]
    pub fn had_by(self, percentage: f32) -> Self {
        Self {
            percentage: Some(percentage),
            ..self
        }
    }

    /// The same achievement, with its description kept from the player.
    #[must_use]
    pub fn hidden(self) -> Self {
        Self {
            hidden: true,
            ..self
        }
    }

    /// The same achievement, which only a server may change.
    #[must_use]
    pub fn protected(self) -> Self {
        Self {
            permission: 1,
            ..self
        }
    }
}

/// What a statistic is at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FakeStatValue {
    /// A whole number.
    Integer(i32),

    /// A number with a fraction.
    Float(f32),
}

/// A statistic of a fake app.
#[derive(Debug, Clone)]
pub struct FakeStat {
    /// The name the game knows it by.
    pub id: String,

    /// What the player would read.
    pub name: String,

    /// What it is at.
    pub value: FakeStatValue,

    /// The lowest value allowed.
    pub min: Option<i32>,

    /// The highest value allowed.
    pub max: Option<i32>,

    /// How far one change may take it.
    pub max_change: Option<i32>,

    /// Whether its value may only grow.
    pub increment_only: bool,

    /// Who may change it.
    pub permission: i32,
}

impl FakeStat {
    /// A statistic that may be set to anything.
    #[must_use]
    pub fn new(id: &str, name: &str, value: FakeStatValue) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            value,
            min: None,
            max: None,
            max_change: None,
            increment_only: false,
            permission: 0,
        }
    }

    /// The same statistic, kept between two values.
    #[must_use]
    pub fn between(self, min: i32, max: i32) -> Self {
        Self {
            min: Some(min),
            max: Some(max),
            ..self
        }
    }

    /// The same statistic, which one change takes that far at most.
    #[must_use]
    pub fn by_at_most(self, max_change: i32) -> Self {
        Self {
            max_change: Some(max_change),
            ..self
        }
    }

    /// The same statistic, which may only grow.
    #[must_use]
    pub fn increment_only(self) -> Self {
        Self {
            increment_only: true,
            ..self
        }
    }

    /// The same statistic, which only an official server may change.
    #[must_use]
    pub fn protected(self) -> Self {
        Self {
            permission: 2,
            ..self
        }
    }
}
