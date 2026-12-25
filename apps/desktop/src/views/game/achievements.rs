//! The achievements of the game.

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::list::{List, ListDelegate, ListItem, ListState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IndexPath, Sizable as _, StyledExt, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, SharedString, WeakEntity, Window, div, px};
use samrr_core::{Achievement, AchievementOrder, AchievementStatus, BulkAction};
use samrr_library::achievement_icon_url;

use super::view::GameView;
use crate::helpers::{change_mark, count, date, notice, picture_frame};
use crate::services::Pictures;

/// The ways to choose which achievements are shown, in the order they are offered.
const STATUSES: [(AchievementStatus, &str); 4] = [
    (AchievementStatus::All, "All"),
    (AchievementStatus::Unlocked, "Unlocked"),
    (AchievementStatus::Locked, "Locked"),
    (AchievementStatus::Changed, "Changed"),
];

/// The orders achievements can be shown in.
const ORDERS: [(AchievementOrder, &str); 3] = [
    (AchievementOrder::Game, "The order of the game"),
    (AchievementOrder::Name, "By name"),
    (AchievementOrder::Unlocked, "Unlocked last first"),
];

/// What is done to every achievement that is shown.
const ACTIONS: [(BulkAction, &str); 3] = [
    (BulkAction::Unlock, "Unlock"),
    (BulkAction::Lock, "Lock"),
    (BulkAction::Invert, "Invert"),
];

/// The achievements that are shown, a row for each.
pub(super) struct AchievementsDelegate {
    /// The places of those that are shown.
    pub shown: Vec<usize>,

    game: WeakEntity<GameView>,
}

impl AchievementsDelegate {
    /// The rows of `game`, none so far.
    pub(super) fn new(game: WeakEntity<GameView>) -> Self {
        Self {
            shown: Vec::new(),
            game,
        }
    }

    /// The place of the achievement on a row.
    pub(super) fn place(&self, row: usize) -> Option<usize> {
        self.shown.get(row).copied()
    }
}

impl ListDelegate for AchievementsDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, _: &gpui_kit::App) -> usize {
        self.shown.len()
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let place = self.place(index.row)?;

        self.game
            .upgrade()?
            .update(cx, |game, cx| game.render_achievement(place, cx))
    }

    fn item_accessibility_label(
        &self,
        index: IndexPath,
        cx: &gpui_kit::App,
    ) -> Option<SharedString> {
        let game = self.game.upgrade()?;
        let editor = game.read(cx).editor()?;
        let place = self.place(index.row)?;
        let name = &editor.game().achievements.get(place)?.name;

        Some(
            format!(
                "{name}, {}",
                if editor.is_unlocked(place) {
                    "unlocked"
                } else {
                    "locked"
                }
            )
            .into(),
        )
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> impl IntoElement {
        let defined = self
            .game
            .upgrade()
            .and_then(|game| Some(game.read(cx).editor()?.game().achievements.len()))
            .unwrap_or(0);

        if defined == 0 {
            notice(
                IconName::Trophy,
                "No achievements",
                "This game only has statistics.",
                cx,
            )
        } else {
            notice(
                IconName::SearchX,
                "None of them",
                "No achievement matches what is searched for and what is shown.",
                cx,
            )
        }
    }

    fn set_selected_index(
        &mut self,
        _: Option<IndexPath>,
        _: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) {
        cx.notify();
    }
}

impl GameView {
    /// The achievements, and how to find one among them.
    pub(super) fn render_achievements(&self, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .child(self.render_achievements_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .pl_3()
                    .pr_1()
                    .child(List::new(&self.achievements)),
            )
    }

    /// Searching, choosing, ordering, and changing many at once.
    fn render_achievements_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.achievements.read(cx).delegate().shown.len();
        let status = self.filter.status;
        let order = self.filter.order;
        let (ordering, changing) = (cx.entity(), cx.entity());

        h_flex()
            .flex_none()
            .gap_2()
            .px_5()
            .py_3()
            .child(
                Input::new(&self.search)
                    .id("search-achievements")
                    .aria_label("Search achievements")
                    .small()
                    .w(px(230.))
                    .cleanable(true)
                    .prefix(
                        Icon::new(IconName::Search)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .child(
                TabBar::new("status")
                    .segmented()
                    .small()
                    .selected_index(
                        STATUSES
                            .iter()
                            .position(|(it, _)| *it == status)
                            .unwrap_or_default(),
                    )
                    .children(STATUSES.map(|(_, name)| Tab::new().label(name)))
                    .on_click(cx.listener(|this, index: &usize, _, cx| {
                        this.filter.status = STATUSES[*index].0;
                        this.refresh(cx);
                    })),
            )
            .child(div().flex_1())
            .child(
                Button::new("order")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowDownUp)
                    .tooltip("Order")
                    .accessibility_label("Order")
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                        ORDERS.into_iter().fold(menu, |menu, (choice, name)| {
                            let game = ordering.clone();

                            menu.item(PopupMenuItem::new(name).checked(choice == order).on_click(
                                move |_, _, cx| {
                                    game.update(cx, |game, cx| {
                                        game.filter.order = choice;
                                        game.refresh(cx);
                                    });
                                },
                            ))
                        })
                    }),
            )
            .child(
                Button::new("change-shown")
                    .small()
                    .outline()
                    .label("Change shown")
                    .dropdown_caret(true)
                    .disabled(shown == 0 || self.task.is_some())
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                        ACTIONS.into_iter().fold(menu, |menu, (action, verb)| {
                            let game = changing.clone();
                            let what = count(shown, "achievement", "achievements");

                            menu.item(PopupMenuItem::new(format!("{verb} {what}")).on_click(
                                move |_, window, cx| {
                                    game.update(cx, |game, cx| {
                                        game.apply_to_shown(action, window, cx);
                                    });
                                },
                            ))
                        })
                    }),
            )
    }

    /// An achievement on its row, which unlocks or locks it when it is clicked.
    fn render_achievement(&mut self, place: usize, cx: &mut Context<Self>) -> Option<ListItem> {
        let editor = self.editor.as_ref()?;
        let achievement = editor.game().achievements.get(place)?.clone();
        let unlocked = editor.is_unlocked(place);
        let changed = editor.is_achievement_changed(place);

        let icon = if unlocked {
            &achievement.icon
        } else {
            &achievement.icon_locked
        };
        let icon = icon.as_ref().and_then(|file| {
            let url = achievement_icon_url(self.app.id, file);

            Pictures::global(cx).update(cx, |pictures, _| pictures.at(&url))
        });

        let row = h_flex()
            .gap_3()
            .child(render_mark(unlocked, achievement.protected, cx))
            .child(picture_frame(icon, px(44.), px(44.), cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .truncate()
                                    .child(SharedString::from(achievement.name.clone())),
                            )
                            .when(achievement.protected, |this| {
                                this.child(Tag::secondary().small().child("Protected"))
                            }),
                    )
                    .child(self.render_description(place, &achievement, cx)),
            )
            .child(render_state(&achievement, unlocked, changed, cx));

        Some(
            ListItem::new(("achievement", place))
                .h(px(64.))
                .pl_2()
                // The scrollbar is drawn over the end of the row.
                .pr_4()
                .rounded(px(6.))
                // The list puts what is in a row past the start of it, which is where the bar goes.
                .when(changed, |item| item.child(change_mark(cx).left(px(-8.))))
                .child(row),
        )
    }

    /// What an achievement takes, or a way to find out for one that keeps it hidden.
    fn render_description(
        &self,
        place: usize,
        achievement: &Achievement,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let secret = achievement.hidden && !achievement.unlocked && !self.revealed.contains(&place);

        let line = h_flex()
            .h(px(20.))
            .gap_2()
            .text_sm()
            .text_color(cx.theme().muted_foreground);

        if !secret {
            return line.child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(achievement.description.clone())),
            );
        }

        line.child("Hidden until it is unlocked").child(
            Button::new(("reveal", place))
                .link()
                .xsmall()
                .label("Show")
                .on_click(cx.listener(move |this, _, _, cx| {
                    // The row is not to take this for a click on itself.
                    cx.stop_propagation();
                    this.reveal(place, cx);
                })),
        )
    }
}

/// The box that is ticked for an achievement that is unlocked.
fn render_mark(unlocked: bool, protected: bool, cx: &gpui_kit::App) -> impl IntoElement {
    let theme = cx.theme();

    h_flex()
        .flex_none()
        .size(px(18.))
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(theme.muted_foreground)
        .when(unlocked, |mark| {
            mark.bg(theme.primary).border_color(theme.primary).child(
                Icon::new(IconName::Check)
                    .xsmall()
                    .text_color(theme.primary_foreground),
            )
        })
        .when(protected, |mark| mark.opacity(0.4))
}

/// When an achievement was unlocked, or what becomes of it once stored.
fn render_state(
    achievement: &Achievement,
    unlocked: bool,
    changed: bool,
    cx: &gpui_kit::App,
) -> impl IntoElement {
    let text = match (changed, unlocked) {
        (true, true) => "Will be unlocked".to_owned(),
        (true, false) => "Will be locked".to_owned(),
        (false, true) => achievement
            .unlocked_at
            .map_or_else(|| "Unlocked".to_owned(), date),
        (false, false) => String::new(),
    };

    div()
        .flex_none()
        .text_xs()
        .text_color(if changed {
            cx.theme().link
        } else {
            cx.theme().muted_foreground
        })
        .when(changed, StyledExt::font_medium)
        .child(text)
}
