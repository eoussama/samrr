//! What can be done to the whole game, in the bar at the top of the window.

use gpui_kit::Context;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::prelude::*;

use super::view::{GameView, Task};
use crate::actions::Reload;
use crate::helpers::Clickable as _;

impl GameView {
    /// How many achievements Steam has as unlocked, or `None` while that is not known or there
    /// are none.
    pub(crate) fn progress_text(&self) -> Option<String> {
        let game = self.editor.as_ref()?.game();
        let all = game.achievements.len();

        (all > 0).then(|| format!("{} of {all} unlocked", game.unlocked_count()))
    }

    /// Whether Steam is still asked for the game, and there is nothing of it to show yet.
    pub(crate) fn is_loading(&self) -> bool {
        self.editor.is_none() && self.task.is_some()
    }

    /// Reloading, showing the game in Steam, and resetting it.
    ///
    /// Windows drags the window by whatever the pointer reaches the bar through, and a click
    /// there never arrives. Each button covers it.
    pub(crate) fn render_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app_id = self.app.id;
        let idle = self.task.is_none();

        h_flex()
            .flex_none()
            .gap_1()
            .child(
                Button::new("reload-game")
                    .ghost()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label("Reload")
                    .tooltip_with_action("Ask Steam again where you stand", &Reload, None)
                    .loading(self.task == Some(Task::Load))
                    .clickable(idle)
                    .occlude()
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_reload(window, cx))),
            )
            .child(
                Button::new("show-in-steam")
                    .ghost()
                    .small()
                    .label("Show in Steam")
                    .cursor_pointer()
                    .occlude()
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("steam://nav/games/details/{app_id}"));
                    }),
            )
            .child(
                Button::new("reset")
                    .ghost()
                    .small()
                    .label("Reset…")
                    .clickable(idle && self.editor.is_some())
                    .occlude()
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_reset(window, cx))),
            )
    }
}
