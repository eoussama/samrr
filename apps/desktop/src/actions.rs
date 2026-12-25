//! What the keyboard can ask for.

use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};

actions!(
    samrr,
    [
        /// Store what was changed in the game that is open.
        StoreChanges,
        /// Ask Steam again where the player stands with the game that is open.
        ReloadGame,
        /// Look for a game to open, or stop looking.
        SearchLibrary,
        /// Go back from the game that is open to the library.
        GoBack,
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

/// The key that goes back, which is that of a browser.
const GO_BACK: &str = if cfg!(target_os = "macos") {
    "cmd-["
} else {
    "alt-left"
};

/// Give each action its keys.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(with_command!("s"), StoreChanges, None),
        KeyBinding::new(with_command!("r"), ReloadGame, None),
        KeyBinding::new("f5", ReloadGame, None),
        KeyBinding::new(with_command!("k"), SearchLibrary, None),
        KeyBinding::new(with_command!("l"), SearchLibrary, None),
        KeyBinding::new(GO_BACK, GoBack, None),
        KeyBinding::new(with_command!("f"), SearchAchievements, None),
        KeyBinding::new(with_command!(","), OpenSettings, None),
        KeyBinding::new(with_command!("q"), Quit, None),
    ]);
}

/// Fill the bar at the top of the screen, which only a Mac has.
pub(crate) fn fill_menu_bar(cx: &App) {
    if cfg!(target_os = "macos") {
        cx.set_menus([Menu::new("Samrr").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Quit Samrr", Quit),
        ])]);
    }
}
