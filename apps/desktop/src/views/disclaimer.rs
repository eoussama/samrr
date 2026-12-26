//! What a player is told before they use Samrr for the first time.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::dialog::DialogFooter;
use gpui_kit::prelude::*;
use gpui_kit::{App, Window};

use crate::helpers::{button, told};
use crate::language::say;
use crate::services::Settings;

/// Where all of it can be read.
pub(crate) const DISCLAIMER: &str = "https://samrr.ouss.es/disclaimer.html";

/// Say what there is to know about the risk, until it is understood, and then do `next`.
pub(crate) fn show_disclaimer(
    next: impl Fn(&mut Window, &mut App) + Clone + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let next = next.clone();

        told(alert, say("risk.title"), say("risk.text"), cx)
            // It goes away when it is understood, and not before.
            .keyboard(false)
            .footer(
                DialogFooter::new()
                    .child(
                        button("read-disclaimer")
                            .label(say("risk.read"))
                            .on_click(|_, _, cx| cx.open_url(DISCLAIMER)),
                    )
                    .child(
                        button("understood")
                            .primary()
                            .label(say("risk.understood"))
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                Settings::update(cx, |settings| settings.understood = true);
                                next(window, cx);
                            }),
                    ),
            )
    });
}
