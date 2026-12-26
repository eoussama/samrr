//! The achievements of the game.

use gpui_kit::TestSupportExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::ButtonVariants as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::list::{List, ListDelegate, ListItem, ListState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{
    ActiveTheme as _, Icon, IndexPath, Sizable as _, StyledExt as _, h_flex, v_flex,
};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, Context, Div, Pixels, SharedString, WeakEntity, Window, div, px, relative};
use samrr_core::{Achievement, AchievementFilter, AchievementOrder, AchievementStatus};
use samrr_library::achievement_icon_url;

use super::table::{GUARDED, ROW, bones, head, undo_button};
use super::view::{GameView, is_wide};
use crate::helpers::{
    Clickable as _, bone, button, date, notice, picture_frame, search_field, text_bone,
};
use crate::services::{Picture, Pictures};

/// The ways to choose which achievements are shown, in the order they are offered.
const STATUSES: [(AchievementStatus, &str); 4] = [
    (AchievementStatus::All, "All"),
    (AchievementStatus::Unlocked, "Unlocked"),
    (AchievementStatus::Locked, "Locked"),
    (AchievementStatus::Changed, "Changed"),
];

/// The orders achievements can be shown in.
const ORDERS: [(AchievementOrder, &str); 3] = [
    (AchievementOrder::Game, "Game order"),
    (AchievementOrder::Name, "By name"),
    (AchievementOrder::Unlocked, "Unlocked last first"),
];

/// How wide a column is, with room to spare and without.
struct Column {
    wide: Pixels,
    narrow: Pixels,
}

/// The column of where Steam has an achievement.
const NOW: Column = Column {
    wide: px(140.),
    narrow: px(124.),
};

/// The column of what becomes of it.
const AFTER: Column = Column {
    wide: px(214.),
    narrow: px(176.),
};

impl Column {
    /// How wide it is in a window that is wide or not.
    fn width(&self, wide: bool) -> Pixels {
        if wide { self.wide } else { self.narrow }
    }
}

/// How wide and high the icon of an achievement is.
const PICTURE: Pixels = px(36.);

/// The achievements that are shown, a row for each.
pub(super) struct AchievementsDelegate {
    /// Whether Shift was held when a row was clicked last. By the time the list tells of the
    /// click, it may not be any more.
    pub with_shift: bool,

    game: WeakEntity<GameView>,
}

impl AchievementsDelegate {
    /// The rows of `game`, none so far.
    pub(super) fn new(game: WeakEntity<GameView>) -> Self {
        Self {
            with_shift: false,
            game,
        }
    }
}

impl ListDelegate for AchievementsDelegate {
    type Item = ListItem;

    fn items_count(&self, _: usize, cx: &gpui_kit::App) -> usize {
        self.game
            .upgrade()
            .map_or(0, |game| game.read(cx).shown.len())
    }

    fn render_item(
        &mut self,
        index: IndexPath,
        window: &mut Window,
        cx: &mut Context<ListState<Self>>,
    ) -> Option<ListItem> {
        let wide = is_wide(window);

        self.game.upgrade()?.update(cx, |game, cx| {
            game.render_achievement(*game.shown.get(index.row)?, wide, cx)
        })
    }

    fn item_accessibility_label(
        &self,
        index: IndexPath,
        cx: &gpui_kit::App,
    ) -> Option<SharedString> {
        let game = self.game.upgrade()?;
        let game = game.read(cx);
        let place = *game.shown.get(index.row)?;
        let achievement = game.editor()?.game().achievements.get(place)?;

        Some(
            format!(
                "{}, {}{}",
                achievement.name,
                if achievement.unlocked {
                    "unlocked"
                } else {
                    "locked"
                },
                if game.selected.contains(&place) {
                    ", selected"
                } else {
                    ""
                },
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
                "no-achievements",
                IconName::Trophy,
                "No achievements",
                "This game only has statistics.",
                cx,
            )
            .test_support()
        } else {
            notice(
                "no-match",
                IconName::SearchX,
                "None of them",
                "No achievement matches what is searched for and what is shown.",
                cx,
            )
            .test_support()
        }
    }

    fn confirm(&mut self, _: bool, window: &mut Window, _: &mut Context<ListState<Self>>) {
        self.with_shift = window.modifiers().shift;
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
    /// The achievements as a table, and what is done with those that are selected.
    pub(super) fn render_achievements(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let wide = is_wide(window);

        v_flex()
            .size_full()
            .child(self.render_achievements_bar(wide, cx))
            .child(self.render_columns(wide, cx))
            .child(div().flex_1().min_h_0().child(if self.is_loading() {
                render_bones(window, cx).into_any_element()
            } else {
                List::new(&self.achievements).p_0().into_any_element()
            }))
    }

    /// Unlocking and locking those that are selected, and choosing which are shown.
    fn render_achievements_bar(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (unlocks, locks) = (self.selected_to(true).len(), self.selected_to(false).len());
        let (can_unlock, can_lock) = if self.task.is_none() {
            (unlocks > 0, locks > 0)
        } else {
            (false, false)
        };
        let numbered = |verb: &str, number: usize| match number {
            0 => verb.to_owned(),
            number => format!("{verb} {number}"),
        };

        h_flex()
            .flex_none()
            .gap_2()
            .px_5()
            .py_3()
            .child(
                button("unlock")
                    .map(|button| if can_unlock { button.info() } else { button })
                    .label(numbered("Unlock", unlocks))
                    .clickable(can_unlock)
                    .on_click(cx.listener(|this, _, _, cx| this.change_selected(true, cx))),
            )
            .child(
                button("lock")
                    .map(|button| {
                        if can_lock {
                            button.danger().outline()
                        } else {
                            button
                        }
                    })
                    .label(numbered("Lock", locks))
                    .clickable(can_lock)
                    .on_click(cx.listener(|this, _, _, cx| this.change_selected(false, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pl_1()
                    .text_sm()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    // The buttons say how many there are where there is no room for this.
                    .children(wide.then(|| selected_text(self.selected.len()))),
            )
            .child(
                search_field(
                    &self.search,
                    "search-achievements",
                    "Search achievements",
                    cx,
                )
                .w(px(if wide { 210. } else { 160. })),
            )
            .child(render_choice(
                "status",
                "Which are shown",
                &STATUSES,
                self.filter.status,
                |filter, status| filter.status = status,
                cx,
            ))
            .child(render_choice(
                "order",
                "Order",
                &ORDERS,
                self.filter.order,
                |filter, order| filter.order = order,
                cx,
            ))
    }

    /// What each column holds, over the box that selects every achievement that is shown.
    fn render_columns(&self, wide: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let selectable = self.selectable().count();
        let selected = self.selected.len();

        head(cx)
            .gap_3()
            .child(
                Checkbox::new("select-shown")
                    .accessibility_label("Select all that are shown")
                    .tooltip("Select all that are shown")
                    .checked(selected > 0 && selected == selectable)
                    .indeterminate(selected > 0 && selected < selectable)
                    .clickable(selectable > 0 && self.task.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.select_shown(cx))),
            )
            .child(div().flex_1().min_w_0().child("Achievement"))
            .child(div().flex_none().w(NOW.width(wide)).child("In Steam now"))
            .child(
                div()
                    .flex_none()
                    .w(AFTER.width(wide))
                    .child("After storing"),
            )
    }

    /// An achievement on its row, which is selected by clicking it.
    fn render_achievement(
        &mut self,
        place: usize,
        wide: bool,
        cx: &mut Context<Self>,
    ) -> Option<ListItem> {
        let editor = self.editor.as_ref()?;
        let achievement = editor.game().achievements.get(place)?.clone();
        let selected = self.selected.contains(&place);

        let icon = if achievement.unlocked {
            &achievement.icon
        } else {
            &achievement.icon_locked
        };
        let icon = icon.as_ref().map_or(Picture::Missing, |file| {
            let url = achievement_icon_url(self.app.id, file);

            Pictures::global(cx).update(cx, |pictures, _| pictures.at(&url))
        });

        let row = h_flex()
            .w_full()
            .h(ROW)
            .px_5()
            .gap_3()
            // On the row and not on what holds it, which has a color for the one clicked last.
            .when(selected, |row| row.bg(cx.theme().accent))
            .child(tick(selected, achievement.protected, cx))
            .child(picture_frame(icon, PICTURE, PICTURE, IconName::Trophy, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(SharedString::from(achievement.name.clone())),
                    )
                    .child(self.render_description(place, &achievement, cx)),
            )
            .child(render_now(&achievement, wide, cx).w(NOW.width(wide)))
            .child(
                self.render_after(place, &achievement, cx)
                    .w(AFTER.width(wide)),
            );

        Some(
            ListItem::new(("achievement", place))
                .when(!achievement.protected, Styled::cursor_pointer)
                .h(ROW)
                .p_0()
                .rounded(px(0.))
                .border_b_1()
                .border_color(cx.theme().border)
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
        let secret = achievement.is_secret() && !self.revealed.contains(&place);

        let line = h_flex()
            .h(px(18.))
            .gap_2()
            .text_xs()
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
            button(("reveal", place))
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

    /// What becomes of an achievement once stored, with the way to take that back.
    fn render_after(&self, place: usize, achievement: &Achievement, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let cell = h_flex().flex_none().gap_1().text_xs();

        if achievement.protected {
            return cell
                .text_color(theme.muted_foreground)
                .child(div().min_w_0().truncate().child(GUARDED));
        }

        let Some(editor) = self
            .editor
            .as_ref()
            .filter(|editor| editor.is_achievement_changed(place))
        else {
            return cell;
        };

        let (text, color) = match (editor.is_unlocked(place), achievement.unlocked_at) {
            (true, _) => ("Will be unlocked", theme.link),
            (false, Some(_)) => ("Will be locked, date lost", theme.danger),
            (false, None) => ("Will be locked", theme.danger),
        };

        cell.child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_medium()
                .text_color(color)
                .child(text),
        )
        .child(
            undo_button(
                ("undo-achievement", place),
                &achievement.name,
                self.task.is_none(),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                // The row is not to take this for a click on itself.
                cx.stop_propagation();
                this.revert_achievement(place, cx);
            })),
        )
    }
}

/// How many achievements are selected, or what that is for.
fn selected_text(selected: usize) -> String {
    match selected {
        0 => "Select achievements to change them".to_owned(),
        selected => format!("{selected} selected"),
    }
}

/// A button that says what is chosen, and offers what else there is.
fn render_choice<T: Copy + PartialEq + 'static>(
    id: &'static str,
    about: &'static str,
    choices: &'static [(T, &'static str)],
    chosen: T,
    choose: fn(&mut AchievementFilter, T),
    cx: &mut Context<GameView>,
) -> impl IntoElement {
    let game = cx.entity();
    let name = choices
        .iter()
        .find(|(choice, _)| *choice == chosen)
        .map_or("", |(_, name)| name);

    button(id)
        .outline()
        .label(name)
        .tooltip(about)
        .accessibility_label(format!("{about}: {name}"))
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            choices.iter().fold(menu, |menu, (choice, name)| {
                let (game, choice) = (game.clone(), *choice);

                menu.item(
                    menu_row(name)
                        .checked(choice == chosen)
                        .on_click(move |_, _, cx| {
                            game.update(cx, |game, cx| {
                                choose(&mut game.filter, choice);
                                game.refresh(cx);
                            });
                        }),
                )
            })
        })
}

/// A row of a menu, which says with a hand that it can be clicked.
fn menu_row(name: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        div().w_full().child(name).child(
            // The menu draws the row around this, so the hand reaches out over all of it.
            div()
                .absolute()
                .top(px(-8.))
                .bottom(px(-8.))
                .left(px(-32.))
                .right(px(-8.))
                .cursor_pointer(),
        )
    })
    .accessibility_label(name)
}

/// The achievements that are still to come.
fn render_bones(window: &Window, cx: &gpui_kit::App) -> impl IntoElement {
    let wide = is_wide(window);

    bones("game-loading", window, cx, move |empty, row| {
        empty
            .gap_3()
            .child(bone(px(16.), px(16.)))
            .child(bone(PICTURE, PICTURE))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(div().w(relative(0.6)).child(text_bone(row, px(12.))))
                    .child(text_bone(row + 3, px(10.))),
            )
            .child(
                div()
                    .flex_none()
                    .w(NOW.width(wide))
                    .child(text_bone(row + 1, px(10.))),
            )
            .child(div().flex_none().w(AFTER.width(wide)))
    })
}

/// The box of a row, ticked while it is selected.
fn tick(selected: bool, protected: bool, cx: &gpui_kit::App) -> impl IntoElement {
    let theme = cx.theme();

    h_flex()
        .flex_none()
        .size(px(16.))
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(theme.input)
        .when(selected, |tick| {
            tick.bg(theme.primary).border_color(theme.primary).child(
                Icon::new(IconName::Check)
                    .xsmall()
                    .text_color(theme.primary_foreground),
            )
        })
        .when(protected, |tick| tick.opacity(0.35))
}

/// Where Steam has an achievement.
fn render_now(achievement: &Achievement, wide: bool, cx: &gpui_kit::App) -> Div {
    div()
        .flex_none()
        .text_xs()
        .truncate()
        .when(!achievement.unlocked, |cell| {
            cell.text_color(cx.theme().muted_foreground)
        })
        .child(now_text(
            achievement.unlocked,
            achievement.unlocked_at,
            wide,
        ))
}

/// Where Steam has an achievement in words, which are fewer where there is less room.
fn now_text(unlocked: bool, at: Option<u32>, wide: bool) -> String {
    match (unlocked, at) {
        (true, Some(at)) if wide => format!("Unlocked {}", date(at)),
        (true, Some(at)) => date(at),
        (true, None) => "Unlocked".to_owned(),
        (false, _) => "Locked".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_how_many_are_selected() {
        assert_eq!(selected_text(0), "Select achievements to change them");
        assert_eq!(selected_text(2), "2 selected");
    }

    #[test]
    fn says_where_steam_has_an_achievement() {
        let at = 1_736_294_400;

        assert_eq!(
            now_text(true, Some(at), true),
            format!("Unlocked {}", date(at))
        );
        assert_eq!(now_text(true, Some(at), false), date(at));
        assert_eq!(now_text(true, None, true), "Unlocked");
        assert_eq!(now_text(false, Some(at), true), "Locked");
    }
}
