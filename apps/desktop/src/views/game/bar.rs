//! What can be done to the whole game, in the bar at the top of the window.

use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::menu::DropdownMenu as _;
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, Window};
use samrr_library::Progress;

use super::super::history::open_history;
use super::super::info::open_info;
use super::view::{GameView, Task};
use crate::actions::Reload;
use crate::helpers::{Clickable as _, button, menu_row};
use crate::language::{h_flex, say, say_with};

impl GameView {
    /// How many achievements Steam has as unlocked, or `None` while that is not known or there
    /// are none.
    pub(crate) fn progress(&self) -> Option<Progress> {
        let game = self.editor.as_ref()?.game();
        let count = |achievements: usize| achievements.try_into().unwrap_or(u32::MAX);

        Progress::new(count(game.unlocked_count()), count(game.achievements.len()))
    }

    /// The same in words.
    pub(crate) fn progress_text(&self) -> Option<String> {
        let Progress { unlocked, total } = self.progress()?;

        Some(say_with(
            "progress",
            &[("unlocked", &unlocked), ("total", &total)],
        ))
    }

    /// Whether Steam is still asked for the game, and there is nothing of it to show yet.
    pub(crate) fn is_loading(&self) -> bool {
        self.editor.is_none() && self.task.is_some()
    }

    /// Reloading, showing the game in Steam, and what else there is.
    pub(crate) fn render_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let app_id = self.app.id;
        let idle = self.task.is_none();

        h_flex()
            .flex_none()
            .gap_1()
            .child(
                button("reload-game")
                    .ghost()
                    .small()
                    .icon(IconName::RefreshCw)
                    .label(say("bar.reload"))
                    .tooltip_with_action(say("bar.reload.about"), &Reload, None)
                    .loading(self.task == Some(Task::Load))
                    .clickable(idle)
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_reload(window, cx))),
            )
            .child(
                button("show-in-steam")
                    .ghost()
                    .small()
                    .label(say("show_in_steam"))
                    .on_click(move |_, _, cx| {
                        cx.open_url(&format!("steam://nav/games/details/{app_id}"));
                    }),
            )
            .child(self.render_more(cx))
    }

    /// Show what there is to know about the game, with what Steam said last of its achievements.
    fn show_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut app = self.app.clone();
        app.activity.progress = self.progress();

        open_info(app, None, window, cx);
    }

    /// What is done now and then, behind one button.
    fn render_more(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let game = cx.entity();

        button("more")
            .ghost()
            .small()
            .label(say("bar.more"))
            .dropdown_caret(true)
            .clickable(self.task.is_none() && self.editor.is_some())
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                let row = |name, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                    let game = game.clone();

                    menu_row(name).on_click(move |_, window, cx| {
                        game.update(cx, |game, cx| act(game, window, cx));
                    })
                };

                menu.item(row(say("card.about"), Self::show_info))
                    .separator()
                    .item(row(say("bar.backup"), Self::back_up))
                    .item(row(say("bar.restore"), Self::restore))
                    .item(row(say("bar.export"), Self::export))
                    .item(row(say("history"), |this, window, cx| {
                        open_history(Some(&this.app), window, cx);
                    }))
                    .separator()
                    .item(row(say("bar.reset"), Self::ask_to_reset))
            })
    }
}
