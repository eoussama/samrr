//! The colors of Samrr, and where it says things.

use std::rc::Rc;

use gpui_kit::component::{Theme, ThemeConfig, ThemeMode, ThemeSet};
use gpui_kit::{Anchor, App, Window};

use super::settings::{Appearance, Settings};

/// The light and the dark colors.
const THEME: &str = include_str!("../../assets/theme.json");

/// Give the components the colors of Samrr, and a corner to say things in.
pub(crate) fn load_theme(cx: &mut App) {
    let set: ThemeSet = serde_json::from_str(THEME).expect("the theme is part of the program");

    Theme::update(cx, |theme| {
        // At the top they would cover the menus, and at the right what stores the changes. The
        // components turn it around by themselves for a language from the right.
        theme.notification.placement = Anchor::BottomLeft;

        for config in set.themes.into_iter().map(Rc::<ThemeConfig>::new) {
            match config.mode {
                ThemeMode::Light => theme.light_theme = config,
                ThemeMode::Dark => theme.dark_theme = config,
            }
        }
    });
}

/// Make the window light or dark, as the settings say.
pub(crate) fn apply_appearance(window: &mut Window, cx: &mut App) {
    match Settings::get(cx).appearance {
        Appearance::System => Theme::sync_system_appearance(Some(window), cx),
        Appearance::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        Appearance::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
}
