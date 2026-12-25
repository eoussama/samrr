//! The library as a page: every game with its picture, over the whole window.

use std::ops::Range;

use gpui_kit::accesskit::Role;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Pixels, SharedString, TestSupportExt as _, div, px, uniform_list,
};

use super::view::{LibraryEvent, LibraryView};
use crate::helpers::{bone, difference_mark, difference_text, kind_icon, picture_frame, text_bone};
use crate::services::Pictures;

/// How much room there is on both sides of the page.
pub(super) const SIDE: Pixels = px(20.);

/// How wide the picture of a game is at least.
const LEAST: f32 = 190.;

/// How high a picture is for its width, which is how the store cuts them.
const HEIGHT_FOR_WIDTH: f32 = 215. / 460.;

/// How much room there is around a picture, in what is clicked.
const AROUND: f32 = 8.;

/// How high the name under a picture is.
const NAME: f32 = 28.;

/// How the games are laid out in a window.
#[derive(Debug, Clone, Copy)]
pub(super) struct Grid {
    /// How many are beside each other.
    pub columns: usize,

    /// How large each picture is.
    width: Pixels,
    height: Pixels,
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
            height: px((width * HEIGHT_FOR_WIDTH).round()),
        }
    }
}

/// A library that is still to come, laid out as it will be, over a window of a height.
pub(super) fn render_grid_bones(grid: Grid, window: Pixels) -> impl IntoElement {
    let row = grid.height + px(2. * AROUND + NAME);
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
                    v_flex()
                        .flex_none()
                        .p(px(AROUND))
                        .child(bone(grid.width, grid.height))
                        .child(
                            h_flex()
                                .h(px(NAME))
                                .w(grid.width)
                                .child(text_bone(row * grid.columns + column, px(12.))),
                        )
                }))
        }))
}

impl LibraryView {
    /// Every game that is shown, with its picture.
    pub(super) fn render_grid(&self, grid: Grid, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.shown_count(cx).div_ceil(grid.columns);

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
        let (app, marked) = {
            let delegate = self.list.read(cx).delegate();
            (
                delegate.app(place)?.clone(),
                delegate.marked() == Some(place),
            )
        };
        let artwork = Pictures::global(cx).update(cx, |pictures, _| pictures.artwork(&app.artwork));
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
            .when(marked, |game| game.bg(under))
            .when(!marked, |game| game.hover(|game| game.bg(over)))
            .child(picture_frame(
                artwork,
                grid.width,
                grid.height,
                kind_icon(app.kind),
                cx,
            ))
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
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(LibraryEvent::Open(app.clone()))));

        Some(game.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::px;

    use super::Grid;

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
