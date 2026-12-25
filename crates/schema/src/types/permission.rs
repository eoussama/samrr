//! Who may change an achievement or a statistic.

/// The bit of a permission that leaves the change to a game server.
const GAME_SERVER: i32 = 0b01;

/// The bit of a permission that leaves the change to an official game server.
const OFFICIAL_GAME_SERVER: i32 = 0b10;

/// Who may change an achievement or a statistic, as the number the schema gives.
///
/// Zero lets the game itself make the change, and so lets Samrr.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Permission(pub i32);

impl Permission {
    /// Whether an achievement with this permission is refused to anything but a server.
    #[must_use]
    pub fn protects_achievement(self) -> bool {
        self.0 & GAME_SERVER != 0 || self.protects_stat()
    }

    /// Whether a statistic with this permission is refused to anything but an official server.
    #[must_use]
    pub fn protects_stat(self) -> bool {
        self.0 & OFFICIAL_GAME_SERVER != 0
    }
}
