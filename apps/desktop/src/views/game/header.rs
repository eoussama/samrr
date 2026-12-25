//! What game it is, and how far the player is with it.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::progress::Progress;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{ActiveTheme as _, Disableable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, SharedString, TestSupportExt as _, div, px};

use super::view::{GameView, Page, Task};
use crate::helpers::picture_frame;
use crate::services::Pictures;

impl GameView {
    /// The picture and the name of the game, how far the player is, and what can be done to
    /// all of it.
    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let artwork = Pictures::global(cx).update(cx, |it, _| it.artwork(&self.app.artwork));

        h_flex()
            .flex_none()
            .gap_4()
            .px_5()
            .pt_4()
            .pb_3()
            .child(picture_frame(artwork, px(150.), px(70.), cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .id("game-name")
                            .test_support()
                            .text_xl()
                            .font_semibold()
                            .truncate()
                            .child(SharedString::from(self.app.name.clone())),
                    )
                    .child(self.render_progress(cx)),
            )
            .child(self.render_actions(cx))
    }

    /// How many achievements are unlocked, with what is to change.
    fn render_progress(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (unlocked, all) = self.editor.as_ref().map_or((0, 0), |editor| {
            (editor.unlocked_count(), editor.game().achievements.len())
        });

        // The share is only drawn, where a pixel is the most it can be off by.
        #[allow(clippy::cast_precision_loss)]
        let share = if all == 0 {
            0.0
        } else {
            unlocked as f32 / all as f32 * 100.0
        };

        h_flex()
            .gap_3()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .when(all > 0, |this| {
                this.child(
                    Progress::new("progress")
                        .value(share)
                        .accessibility_label("Achievements unlocked")
                        .w(px(180.)),
                )
                .child(
                    div()
                        .id("unlocked-count")
                        .test_support()
                        .child(format!("{unlocked} of {all} unlocked")),
                )
            })
            .child(format!("AppID {}", self.app.id))
    }

    /// Reloading, and what is done seldom.
    fn render_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let game = cx.entity();
        let app_id = self.app.id;
        let idle = self.task.is_none();
        let can_reset = idle && self.editor.is_some();

        h_flex()
            .flex_none()
            .gap_1()
            .child(
                Button::new("reload-game")
                    .ghost()
                    .icon(IconName::RefreshCw)
                    .tooltip("Ask Steam again")
                    .accessibility_label("Ask Steam again")
                    .loading(self.task == Some(Task::Load))
                    .disabled(!idle)
                    .on_click(cx.listener(|this, _, window, cx| this.ask_to_reload(window, cx))),
            )
            .child(
                Button::new("more")
                    .ghost()
                    .icon(IconName::Ellipsis)
                    .tooltip("More")
                    .accessibility_label("More")
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                        let reset = |name: &'static str, achievements_too: bool| {
                            let game = game.clone();

                            PopupMenuItem::new(name)
                                .disabled(!can_reset)
                                .danger()
                                .on_click(move |_, window, cx| {
                                    game.update(cx, |game, cx| {
                                        game.ask_to_reset(achievements_too, window, cx);
                                    });
                                })
                        };

                        menu.item(
                            PopupMenuItem::new("Show in Steam").on_click(move |_, _, cx| {
                                cx.open_url(&format!("steam://nav/games/details/{app_id}"));
                            }),
                        )
                        .separator()
                        .item(reset("Reset statistics…", false))
                        .item(reset("Reset statistics and achievements…", true))
                    }),
            )
    }

    /// The two sides of the game.
    pub(super) fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (achievements, stats) = self.editor.as_ref().map_or((0, 0), |editor| {
            (editor.game().achievements.len(), editor.game().stats.len())
        });

        TabBar::new("pages")
            .underline()
            .px_5()
            .selected_index(match self.page {
                Page::Achievements => 0,
                Page::Stats => 1,
            })
            .child(Tab::new().label(format!("Achievements  {achievements}")))
            .child(Tab::new().label(format!("Statistics  {stats}")))
            .on_click(cx.listener(|this, index: &usize, _, cx| {
                this.page = if *index == 0 {
                    Page::Achievements
                } else {
                    Page::Stats
                };
                cx.notify();
            }))
    }
}
