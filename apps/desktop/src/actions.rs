//! What the keyboard can ask for.

use gpui_kit::{App, KeyBinding, Menu, MenuItem, actions};

use crate::language::say;

actions!(
    samrr,
    [
        /// Store what was changed in the game that is open.
        StoreChanges,
        /// Ask Steam again where the player stands with the game that is open, or for the library
        /// while none is.
        Reload,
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

/// Give each action its key. There is one for each, which the button that does the same names.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(with_command!("s"), StoreChanges, None),
        KeyBinding::new(with_command!("r"), Reload, None),
        KeyBinding::new(with_command!("k"), SearchLibrary, None),
        KeyBinding::new(GO_BACK, GoBack, None),
        KeyBinding::new(with_command!("f"), SearchAchievements, None),
        KeyBinding::new(with_command!(","), OpenSettings, None),
        KeyBinding::new(with_command!("q"), Quit, None),
    ]);
}

/// Fill the bar at the top of the screen, which only a Mac has and any other system leaves out.
pub(crate) fn fill_menu_bar(cx: &App) {
    cx.set_menus([Menu::new("Samrr").items([
        MenuItem::action(say("menu.settings"), OpenSettings),
        MenuItem::separator(),
        MenuItem::action(say("menu.quit"), Quit),
    ])]);
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    #[gpui_kit::test]
    fn a_mac_has_a_menu_for_the_settings_and_to_quit(cx: &mut TestAppContext) {
        let menus = cx.update(|cx| {
            fill_menu_bar(cx);

            cx.get_menus().unwrap()
        });

        assert_eq!(menus.len(), 1);
        assert_eq!(menus[0].name, "Samrr");
        assert_eq!(menus[0].items.len(), 3);
    }
}
