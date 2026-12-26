//! Which language the window speaks.

use gpui_kit::base::LayoutDirection;
use gpui_kit::component::{Theme, set_locale};
use gpui_kit::{Anchor, App, Context, Global, Window};

use super::settings::Settings;
use crate::actions::fill_menu_bar;
use crate::language::{Language, speak};

/// The language of the system, for whoever chose no other.
struct OfSystem(Language);

impl Global for OfSystem {}

/// The language that is spoken. A view that keeps a text for longer observes this.
struct Spoken;

impl Global for Spoken {}

/// Learn which language the system speaks, from the name it gives it, and speak the one that was
/// chosen.
pub(crate) fn init_language(of_system: Option<&str>, cx: &mut App) {
    cx.set_global(OfSystem(of_system.map_or_default(Language::of_system)));
    apply_language(cx);
}

/// Speak the language the settings say, or that of the system.
pub(crate) fn apply_language(cx: &mut App) {
    let of_system = cx.global::<OfSystem>().0;
    let language = Settings::get(cx).language.unwrap_or(of_system);
    let direction = if language.is_from_the_right() {
        LayoutDirection::Rtl
    } else {
        LayoutDirection::Ltr
    };

    speak(language);
    set_locale(language.code());
    direction.set_global(cx);
    Theme::update(cx, |theme| {
        // At the top it would cover the menus, and at the other side what stores the changes.
        theme.notification.placement = if language.is_from_the_right() {
            Anchor::BottomRight
        } else {
            Anchor::BottomLeft
        };
    });
    fill_menu_bar(cx);
    cx.set_global(Spoken);
    cx.refresh_windows();
}

/// Do something each time another language is spoken, for as long as the view is there.
pub(crate) fn when_spoken<V: 'static>(
    window: &mut Window,
    cx: &mut Context<V>,
    act: impl FnMut(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> gpui_kit::Subscription {
    cx.observe_global_in::<Spoken>(window, act)
}
