//! What the keyboard can ask for.

use gpui_kit::{App, KeyBinding, actions};

actions!(
    samrr,
    [
        /// Store what was changed in the game that is open.
        StoreChanges,
        /// Ask Steam again where the player stands with the game that is open.
        ReloadGame,
        /// Go to the field that searches the library.
        SearchLibrary,
        /// Go to the field that searches the achievements.
        SearchAchievements,
        /// Open the settings.
        OpenSettings,
        /// Close Samrr.
        Quit,
    ]
);

/// A key pressed with Command on a Mac, and with Control anywhere else.
macro_rules! with_command {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// Give each action its keys.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(with_command!("s"), StoreChanges, None),
        KeyBinding::new(with_command!("r"), ReloadGame, None),
        KeyBinding::new("f5", ReloadGame, None),
        KeyBinding::new(with_command!("l"), SearchLibrary, None),
        KeyBinding::new(with_command!("f"), SearchAchievements, None),
        KeyBinding::new(with_command!(","), OpenSettings, None),
        KeyBinding::new(with_command!("q"), Quit, None),
    ]);
}
