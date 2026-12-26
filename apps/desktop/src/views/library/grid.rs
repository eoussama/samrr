//! The library as a page: every game with its picture, over the whole window.

use std::ops::Range;

use gpui_kit::accesskit::Role;
use gpui_kit::assets::IconName;
use gpui_kit::base::LogicalStyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, ElementId, Pixels, SharedString, TestSupportExt as _, div, px,
    uniform_list,
};
use samrr_library::{Activity, App, AppOrder};

use super::super::info::open_info;
use super::view::{LibraryView, OpenApp};
use crate::helpers::{
    app_picture, artwork_height, bone, button, date, difference_mark, difference_text, duration,
    text_bone,
};
use crate::language::{h_flex, say, say_with};
use crate::services::Settings;

/// How much room there is on both sides of the page.
pub(super) const SIDE: Pixels = px(20.);

/// How wide the picture of a game is at least.
const LEAST: f32 = 190.;

/// How much room there is around a picture, in what is clicked.
const AROUND: f32 = 8.;

/// How far what is on a picture is from its corner, that room included.
const CORNER: f32 = AROUND + 6.;

/// How high the name under a picture is.
const NAME: f32 = 26.;

/// How high what is known of a game is, under its name.
const DETAILS: f32 = 18.;

/// What a game is called for what is on it, which shows itself while the pointer is over it.
const CARD: &str = "game";

/// How the games are laid out in a window.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grid {
    /// How many are beside each other.
    pub columns: usize,

    /// How wide each picture is.
    width: Pixels,
}

impl Grid {
    /// As many beside each other as a window of a width has room for.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn new(window: Pixels) -> Self {
        let room = f32::from(window) - 2. * (f32::from(SIDE) - AROUND);
        let columns = (room / (LEAST + 2. * AROUND)).floor().clamp(1., 64.);
        let width = (room / columns).floor() - 2. * AROUND;

        Self {
            columns: columns as usize,
            width: px(width),
        }
    }
}

/// A library that is still to come, laid out as it will be, over a window of a height.
pub(super) fn render_grid_bones(grid: Grid, window: Pixels) -> impl IntoElement {
    let height = artwork_height(grid.width);
    let row = height + px(2. * AROUND + NAME + DETAILS);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let rows = (window / row).ceil() as usize;

    v_flex()
        .id("library-loading")
        .test_support()
        .size_full()
        .overflow_hidden()
        .pt(px(AROUND))
        .children((0..rows).map(|row| {
            h_flex()
                .flex_none()
                .px(SIDE - px(AROUND))
                .children((0..grid.columns).map(|column| {
                    let place = row * grid.columns + column;

                    v_flex()
                        .id(("app-loading", place))
                        .test_support()
                        .flex_none()
                        .p(px(AROUND))
                        .child(bone(grid.width, height))
                        .child(
                            h_flex()
                                .h(px(NAME))
                                .w(grid.width)
                                .child(text_bone(place, px(12.))),
                        )
                        .child(
                            h_flex()
                                .h(px(DETAILS))
                                .w(grid.width)
                                .child(text_bone(place + 2, px(9.))),
                        )
                }))
        }))
}

impl LibraryView {
    /// Every game that is shown, with its picture.
    pub(super) fn render_grid(&self, grid: Grid, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.found.places.len().div_ceil(grid.columns);

        div()
            .size_full()
            .pt(px(AROUND))
            .relative()
            .child(
                uniform_list(
                    "games",
                    rows,
                    cx.processor(move |this, rows, _, cx| this.render_grid_rows(grid, rows, cx)),
                )
                .size_full()
                .track_scroll(&self.grid_scroll),
            )
            .vertical_scrollbar(&self.grid_scroll)
    }

    /// The rows that are in sight.
    fn render_grid_rows(
        &mut self,
        grid: Grid,
        rows: Range<usize>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        rows.map(|row| {
            let places = row * grid.columns..(row + 1) * grid.columns;

            h_flex()
                .px(SIDE - px(AROUND))
                .children(places.filter_map(|place| self.render_game(grid, place, cx)))
                .into_any_element()
        })
        .collect()
    }

    /// A game, which is opened by clicking it.
    fn render_game(
        &mut self,
        grid: Grid,
        place: usize,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let app = self.app(place)?.clone();
        let marked = self.marked() == Some(place);
        let filter = &Settings::get(cx).filter;
        let pinned = filter.pinned.contains(&app.id);
        let details = details_text(&app.activity, filter.order);
        let name = SharedString::from(app.name.clone());
        let words = difference_text(&app).map(SharedString::from);
        let theme = cx.theme();
        let (over, under) = (theme.list_hover, theme.accent);

        let game = v_flex()
            .id(("app", app.id))
            .test_support()
            .role(Role::Button)
            .aria_label(name.clone())
            .flex_none()
            .p(px(AROUND))
            .rounded(px(8.))
            .cursor_pointer()
            .relative()
            .group(CARD)
            .when(marked, |game| game.bg(under))
            .when(!marked, |game| game.hover(|game| game.bg(over)))
            .child(app_picture(&app, grid.width, cx))
            .child(
                h_flex()
                    .h(px(NAME))
                    .w(grid.width)
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .font_medium()
                            .truncate()
                            .child(name.clone()),
                    )
                    .children(difference_mark(&app, cx)),
            )
            .child(
                h_flex()
                    .h(px(DETAILS))
                    .w(grid.width)
                    .gap_2()
                    .justify_between()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .children(details.map(|text| div().truncate().child(text))),
            )
            // What is pinned says so. Otherwise it is there for who reaches for it.
            .child(
                corner(pinned || marked)
                    .inset_e(px(CORNER), cx)
                    .child(render_pin(app.id, &app.name, pinned, cx)),
            )
            .child(
                corner(marked)
                    .inset_s(px(CORNER), cx)
                    .child(render_info(app.clone(), cx)),
            )
            // The name does not always fit, and not everyone knows a mark.
            .tooltip(move |window, cx| {
                let (name, words) = (name.clone(), words.clone());

                Tooltip::element(move |_, cx| {
                    v_flex()
                        .child(name.clone())
                        .children(words.clone().map(|words| {
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child(words)
                        }))
                })
                .build(window, cx)
            })
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenApp(app.clone()))));

        Some(game.into_any_element())
    }
}

/// What is in an upper corner of a card, which is only there while the pointer is on the card when
/// it is not `shown`.
fn corner(shown: bool) -> Div {
    div().absolute().top(px(CORNER)).when(!shown, |corner| {
        corner.invisible().group_hover(CARD, Styled::visible)
    })
}

/// A button on the picture of a card.
fn card_button(id: impl Into<ElementId>, cx: &gpui_kit::App) -> Button {
    button(id).small().outline().bg(cx.theme().background)
}

/// The button that shows a game before all others.
fn render_pin(
    app_id: u32,
    name: &str,
    pinned: bool,
    cx: &mut Context<LibraryView>,
) -> impl IntoElement {
    let about = say(if pinned { "card.unpin" } else { "card.pin" });

    card_button(("pin", app_id), cx)
        .icon(Icon::new(IconName::Pin).when(pinned, |icon| icon.text_color(cx.theme().link)))
        .tooltip(about)
        .accessibility_label(format!("{about}: {name}"))
        .on_click(cx.listener(move |this, _, _, cx| {
            // The card is not to take this for a click on itself.
            cx.stop_propagation();
            this.toggle_pin(app_id, cx);
        }))
}

/// The button that shows what there is to know about a game.
fn render_info(app: App, cx: &mut Context<LibraryView>) -> impl IntoElement {
    card_button(("info", app.id), cx)
        .icon(IconName::Info)
        .tooltip(say("card.about"))
        .accessibility_label(say_with("card.about.name", &[("name", &app.name)]))
        .on_click(cx.listener(move |_, _, window, cx| {
            let library = cx.weak_entity();

            // The card is not to take this for a click on itself.
            cx.stop_propagation();
            open_info(app.clone(), Some(library), window, cx);
        }))
}

/// What is known of a game, for both ends of a line: how much of it is unlocked, and what the
/// games are in the order of.
fn details_text(activity: &Activity, order: AppOrder) -> [String; 2] {
    let progress = activity.progress.map_or_default(|it| {
        say_with(
            "progress.short",
            &[("unlocked", &it.unlocked), ("total", &it.total)],
        )
    });

    let played = match order {
        AppOrder::Name | AppOrder::Progress => String::new(),
        AppOrder::LastPlayed => activity
            .last_played
            .map_or_else(|| say("card.never_played").to_owned(), date),
        AppOrder::Played => activity.minutes.map_or_default(duration),
    };

    [progress, played]
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;
    use samrr_library::{Activity, AppOrder, Progress};

    use super::{Grid, details_text};

    #[test]
    fn says_of_a_game_what_the_games_are_in_the_order_of() {
        let played = Activity {
            minutes: Some(90),
            last_played: Some(1_735_689_600 + 7 * 86_400),
            progress: Progress::new(11, 28),
            progress_at: None,
        };
        let told = |order| details_text(&played, order);

        assert_eq!(told(AppOrder::Name), ["11 of 28", ""]);
        assert_eq!(told(AppOrder::Progress), ["11 of 28", ""]);
        assert_eq!(told(AppOrder::Played), ["11 of 28", "1.5 h"]);
        assert!(told(AppOrder::LastPlayed)[1].ends_with("Jan 2025"));

        let nothing = Activity::default();
        assert_eq!(details_text(&nothing, AppOrder::Played), ["", ""]);
        assert_eq!(
            details_text(&nothing, AppOrder::LastPlayed),
            ["", "Never played"],
        );
    }

    #[test]
    fn fills_the_window_whatever_its_width() {
        for width in [900., 1180., 1920., 3840.] {
            let grid = Grid::new(px(width));
            #[allow(clippy::cast_precision_loss)]
            let taken = grid.columns as f32 * (f32::from(grid.width) + 16.) + 24.;

            assert!(taken <= width, "{taken} of {width}");
            assert!(width - taken < 32., "{taken} of {width}");
            assert!(f32::from(grid.width) >= 190.);
        }
    }

    #[test]
    fn has_a_column_even_where_there_is_no_room() {
        assert_eq!(Grid::new(px(100.)).columns, 1);
    }
}
