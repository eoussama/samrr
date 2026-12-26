//! What a player is told before they use Samrr for the first time.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Window};

use crate::helpers::button;
use crate::services::Settings;

/// Where all of it can be read.
pub(crate) const DISCLAIMER: &str = "https://samrr.ouss.es/disclaimer.html";

/// Say what there is to know about the risk, until it is understood, and then do `next`.
pub(crate) fn show_disclaimer<V: 'static>(
    next: impl Fn(&mut V, &mut Window, &mut Context<V>) + Clone + 'static,
    window: &mut Window,
    cx: &mut Context<V>,
) {
    let view = cx.weak_entity();

    window.open_alert_dialog(cx, move |alert, _, _| {
        let (view, next) = (view.clone(), next.clone());
        let understood = move |window: &mut Window, cx: &mut App| {
            Settings::update(cx, |settings| settings.understood = true);

            // Once the window is gone, there is nothing to go on with.
            let _ = view.update(cx, |view, cx| next(view, window, cx));
        };

        alert
            .title("Before you start")
            .description(
                "You use Samrr at your own risk. Changing achievements and statistics can go \
                 against the rules of Steam or of a game, and what comes of it for your account \
                 is your own responsibility. Samrr is not made for games that are played against \
                 others.",
            )
            // It goes away when it is understood, and not before.
            .keyboard(false)
            .footer(
                DialogFooter::new()
                    .child(
                        button("read-disclaimer")
                            .label("Read the disclaimer")
                            .on_click(|_, _, cx| cx.open_url(DISCLAIMER)),
                    )
                    .child(
                        button("understood")
                            .primary()
                            .label("I understand")
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                understood(window, cx);
                            }),
                    ),
            )
    });
}
